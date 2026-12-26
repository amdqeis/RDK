use chrono::{NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::auth::AuthSession;
use crate::domain::enums::{normalize_kb, normalize_rt, normalize_rw};
use crate::domain::report::{
    DashboardQuery, DashboardSummary, FamilyReportItem, FamilyReportKind,
    NormalizedReportParams, PersonReportItem, PersonReportKind, ReportQuery, ReportResponse,
    ReportSummary,
};
use crate::error::AppError;
use crate::repository::redis::RedisCache;
use crate::repository::report_repo::ReportRepo;

const SUMMARY_CACHE_TTL_SECS: u64 = 300;
const MAX_PAGE_SIZE: i64 = 100;
const MAX_REPORT_OFFSET: i64 = 10_000_000;
const MAX_SEARCH_CHARS: usize = 200;
const MIN_REFERENCE_DATE_YEAR: i32 = 1901;

#[derive(Serialize, Deserialize)]
struct CachedSummaryEntry {
    filtered_total: i64,
    summary: ReportSummary,
}

#[derive(Clone)]
pub struct ReportService {
    repo: ReportRepo,
    redis: RedisCache,
}

impl ReportService {
    pub fn new(repo: ReportRepo, redis: RedisCache) -> Self {
        Self { repo, redis }
    }

    pub async fn get_dashboard_summary(
        &self,
        actor: &AuthSession,
        query: DashboardQuery,
    ) -> Result<DashboardSummary, AppError> {
        let reference_date = match query.reference_date.as_deref().map(str::trim) {
            Some(raw) if !raw.is_empty() => NaiveDate::parse_from_str(raw, "%Y-%m-%d")
                .map_err(|_| {
                    AppError::BadRequest(
                        "Format reference_date tidak valid. Gunakan YYYY-MM-DD.".to_string(),
                    )
                })?,
            _ => Utc::now().date_naive(),
        };
        if reference_date < NaiveDate::from_ymd_opt(1901, 1, 1).expect("valid minimum date") {
            return Err(AppError::BadRequest(
                "reference_date terlalu lama untuk perhitungan kelompok usia.".to_string(),
            ));
        }
        let rw_scope = actor.role.rw_filter();
        let (totals, per_rw) = self
            .repo
            .dashboard_summary(rw_scope.as_deref(), reference_date)
            .await?;
        Ok(DashboardSummary {
            scope: rw_scope.as_deref().unwrap_or("all").to_string(),
            reference_date,
            totals,
            per_rw: actor.role.is_admin().then_some(per_rw),
        })
    }

    pub async fn get_family_report(
        &self,
        actor: &AuthSession,
        kind: FamilyReportKind,
        query: ReportQuery,
    ) -> Result<ReportResponse<FamilyReportItem>, AppError> {
        let mut params = normalize_params(query)?;
        apply_scope_filters(actor, &mut params)?;
        let rw_scope = actor.role.rw_filter();
        let scope_label = params.rw_filter.as_deref().or(rw_scope.as_deref()).unwrap_or("all");
        let report_name = kind.cache_name();

        let (cache_key, cached_entry) = if params.search.is_none() && params.rw_filter.is_none() && params.rt_filter.is_none() && params.kb_filter.is_none() {
            let ref_key = if kind.uses_reference_date() {
                params.reference_date.format("%Y-%m-%d").to_string()
            } else {
                "none".to_string()
            };
            self.lookup_summary_cache(report_name, scope_label, &ref_key)
                .await
        } else {
            (None, None)
        };

        let cache_hit = cached_entry.is_some();
        let (fresh_total, data, fresh_summary) = self
            .repo
            .query_family_report(kind, rw_scope.as_deref(), &params, !cache_hit, true)
            .await?;

        let (filtered_total, summary) = match cached_entry {
            Some(entry) => (entry.filtered_total, entry.summary),
            None => {
                let total = fresh_total
                    .ok_or_else(|| AppError::Internal("missing report total".to_string()))?;
                let s = fresh_summary
                    .ok_or_else(|| AppError::Internal("missing report summary".to_string()))?;
                if let Some(key) = cache_key {
                    let entry = CachedSummaryEntry {
                        filtered_total: total,
                        summary: s.clone(),
                    };
                    self.redis
                        .set_json_ex(&key, &entry, SUMMARY_CACHE_TTL_SECS)
                        .await;
                }
                (total, s)
            }
        };

        Ok(ReportResponse {
            report: report_name,
            scope: scope_label.to_string(),
            reference_date: if kind.uses_reference_date() {
                Some(params.reference_date)
            } else {
                None
            },
            page: params.page,
            page_size: params.page_size,
            filtered_total,
            summary,
            cache_hit,
            data,
        })
    }

    pub async fn get_person_report(
        &self,
        actor: &AuthSession,
        kind: PersonReportKind,
        query: ReportQuery,
    ) -> Result<ReportResponse<PersonReportItem>, AppError> {
        let mut params = normalize_params(query)?;
        apply_scope_filters(actor, &mut params)?;
        let rw_scope = actor.role.rw_filter();
        let scope_label = params.rw_filter.as_deref().or(rw_scope.as_deref()).unwrap_or("all");
        let report_name = kind.cache_name();

        let (cache_key, cached_entry) = if params.search.is_none() && params.rw_filter.is_none() && params.rt_filter.is_none() && params.kb_filter.is_none() {
            let ref_key = params.reference_date.format("%Y-%m-%d").to_string();
            self.lookup_summary_cache(report_name, scope_label, &ref_key)
                .await
        } else {
            (None, None)
        };

        let cache_hit = cached_entry.is_some();
        let (fresh_total, data, fresh_summary) = self
            .repo
            .query_person_report(kind, rw_scope.as_deref(), &params, !cache_hit)
            .await?;

        let (filtered_total, summary) = match cached_entry {
            Some(entry) => (entry.filtered_total, entry.summary),
            None => {
                let total = fresh_total
                    .ok_or_else(|| AppError::Internal("missing report total".to_string()))?;
                let s = fresh_summary
                    .ok_or_else(|| AppError::Internal("missing report summary".to_string()))?;
                if let Some(key) = cache_key {
                    let entry = CachedSummaryEntry {
                        filtered_total: total,
                        summary: s.clone(),
                    };
                    self.redis
                        .set_json_ex(&key, &entry, SUMMARY_CACHE_TTL_SECS)
                        .await;
                }
                (total, s)
            }
        };

        Ok(ReportResponse {
            report: report_name,
            scope: scope_label.to_string(),
            reference_date: Some(params.reference_date),
            page: params.page,
            page_size: params.page_size,
            filtered_total,
            summary,
            cache_hit,
            data,
        })
    }

    async fn lookup_summary_cache(
        &self,
        report: &str,
        scope: &str,
        ref_key: &str,
    ) -> (Option<String>, Option<CachedSummaryEntry>) {
        let ver_key = if scope == "all" {
            "rdk:ver:all".to_string()
        } else {
            format!("rdk:ver:rw:{scope}")
        };

        let Some(version) = self.redis.get_u64(&ver_key).await else {
            return (None, None);
        };
        let key = format!("rdk:report:summary2:{report}:{scope}:{ref_key}:v{version}");
        let cached = self.redis.get_json::<CachedSummaryEntry>(&key).await;
        (Some(key), cached)
    }
}

pub(crate) fn normalize_params(query: ReportQuery) -> Result<NormalizedReportParams, AppError> {
    let page = query.page.max(1);
    let page_size = query.page_size.clamp(1, MAX_PAGE_SIZE);
    let offset = page
        .checked_sub(1)
        .and_then(|previous_page| previous_page.checked_mul(page_size))
        .filter(|offset| *offset <= MAX_REPORT_OFFSET)
        .ok_or_else(|| {
            AppError::BadRequest(format!(
                "Nomor halaman terlalu besar; offset maksimal {MAX_REPORT_OFFSET}."
            ))
        })?;
    let search = query
        .search
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if search
        .as_deref()
        .is_some_and(|value| value.chars().count() > MAX_SEARCH_CHARS)
    {
        return Err(AppError::BadRequest(format!(
            "Pencarian maksimal {MAX_SEARCH_CHARS} karakter."
        )));
    }
    let sort_by = query
        .sort_by
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    if !matches!(sort_by.as_str(), "" | "kk" | "head" | "rt" | "rw" | "kb" | "name" | "dob" | "gender" | "disability" | "pendidikan") {
        return Err(AppError::BadRequest("Kolom pengurutan tidak dikenal.".to_string()));
    }
    let sort_asc = match query.sort_dir.as_deref().map(str::trim) {
        None | Some("") => true,
        Some(value) if value.eq_ignore_ascii_case("asc") => true,
        Some(value) if value.eq_ignore_ascii_case("desc") => false,
        _ => return Err(AppError::BadRequest("Arah pengurutan harus asc atau desc.".to_string())),
    };

    let reference_date = match query.reference_date.as_deref().map(str::trim) {
        Some(raw) if !raw.is_empty() => NaiveDate::parse_from_str(raw, "%Y-%m-%d").map_err(|_| {
            AppError::BadRequest(
                "Format reference_date tidak valid. Gunakan YYYY-MM-DD.".to_string(),
            )
        })?,
        _ => Utc::now().date_naive(),
    };
    if reference_date
        < NaiveDate::from_ymd_opt(MIN_REFERENCE_DATE_YEAR, 1, 1)
            .expect("valid minimum reference date")
    {
        return Err(AppError::BadRequest(
            "reference_date terlalu lama untuk perhitungan kelompok usia.".to_string(),
        ));
    }

    Ok(NormalizedReportParams {
        page,
        page_size,
        offset,
        search,
        sort_by,
        sort_asc,
        reference_date,
        rw_filter: query.rw.map(|value| value.trim().to_string()).filter(|value| !value.is_empty()),
        rt_filter: query.rt.map(|value| value.trim().to_string()).filter(|value| !value.is_empty()),
        kb_filter: query.kb.map(|value| value.trim().to_string()).filter(|value| !value.is_empty()),
    })
}

pub(crate) fn apply_scope_filters(actor: &AuthSession, params: &mut NormalizedReportParams) -> Result<(), AppError> {
    if let Some(raw_rw) = params.rw_filter.take() {
        let rw = normalize_rw(&raw_rw)?;
        if !actor.role.can_access_rw(&rw) {
            return Err(AppError::Forbidden("Anda tidak memiliki akses ke wilayah RW tersebut.".to_string()));
        }
        params.rw_filter = Some(rw);
    }
    if let Some(raw_rt) = params.rt_filter.take() {
        params.rt_filter = Some(normalize_rt(&raw_rt)?);
    }
    if let Some(raw_kb) = params.kb_filter.take() {
        params.kb_filter = Some(normalize_kb(&raw_kb)?.to_string());
    }
    Ok(())
}
