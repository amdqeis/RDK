use std::collections::{BTreeMap, HashMap};

use chrono::{Months, NaiveDate};
use sqlx::{PgConnection, PgPool, Postgres, QueryBuilder, Row};

use crate::domain::enums::{KB_METHODS, KB_NONE};
use crate::domain::report::{
    DashboardRwCounts, DashboardTotals, ExportFamilyRow, ExportMemberRow, FamilyMemberSummary,
    FamilyReportItem, FamilyReportKind, NormalizedReportParams, PersonReportItem,
    PersonReportKind, ReportSummary,
};
use crate::error::AppError;

pub const MAX_EXPORT_ROWS: i64 = 100_000;
const MAX_EXPORT_WORK_CELLS: i64 = 1_200_000;

#[derive(Clone)]
pub struct ReportRepo {
    pool: PgPool,
}

impl ReportRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn csv_family_rows(
        &self,
        kind: FamilyReportKind,
        rw_scope: Option<&str>,
        params: &NormalizedReportParams,
    ) -> Result<Vec<FamilyReportItem>, AppError> {
        let (_, rows, _) = self
            .query_family_report(kind, rw_scope, params, false, false)
            .await?;
        Ok(rows)
    }

    pub async fn csv_person_rows(
        &self,
        kind: PersonReportKind,
        rw_scope: Option<&str>,
        params: &NormalizedReportParams,
    ) -> Result<Vec<PersonReportItem>, AppError> {
        let (_, rows, _) = self
            .query_person_report(kind, rw_scope, params, false)
            .await?;
        Ok(rows)
    }

    pub async fn dashboard_summary(
        &self,
        rw_scope: Option<&str>,
        reference_date: NaiveDate,
    ) -> Result<(DashboardTotals, BTreeMap<String, DashboardRwCounts>), AppError> {
        let toddler_cutoff = sub_years(reference_date, 5);
        let youth_cutoff = sub_years(reference_date, 10);
        let youth_lower = sub_years(reference_date, 25);
        let wus_cutoff = sub_years(reference_date, 15);
        let wus_lower = sub_years(reference_date, 50);
        let elderly_cutoff = sub_years(reference_date, 60);
        let rows = sqlx::query(
            r#"
            WITH person_by_family AS (
                SELECT
                    p.family_id,
                    COUNT(*)::bigint AS persons,
                    COUNT(*) FILTER (WHERE p.dob > $2 AND p.dob <= $3)::bigint AS toddlers,
                    COUNT(*) FILTER (WHERE p.menikah = 'Belum Menikah' AND p.dob > $4 AND p.dob <= $5)::bigint AS unmarried_youth,
                    COUNT(*) FILTER (WHERE p.gender = 'Perempuan' AND p.dob > $6 AND p.dob <= $7)::bigint AS women_15_49,
                    COUNT(*) FILTER (WHERE p.dob <= $8)::bigint AS elderly
                FROM person p
                JOIN family scoped ON scoped.kk = p.family_id
                WHERE ($1::text IS NULL OR scoped.rw = $1)
                GROUP BY p.family_id
            ), scoped_families AS (
                SELECT
                    f.rw,
                    f.status_hamil,
                    f.disability,
                    f.putus_sekolah,
                    COALESCE(pf.persons, 0)::bigint AS persons,
                    COALESCE(pf.toddlers, 0)::bigint AS toddlers,
                    COALESCE(pf.unmarried_youth, 0)::bigint AS unmarried_youth,
                    COALESCE(pf.women_15_49, 0)::bigint AS women_15_49,
                    COALESCE(pf.elderly, 0)::bigint AS elderly
                FROM family f
                LEFT JOIN person_by_family pf ON pf.family_id = f.kk
                WHERE ($1::text IS NULL OR f.rw = $1)
            )
            SELECT
                GROUPING(rw)::int AS is_total,
                rw,
                COUNT(*) FILTER (WHERE persons > 0)::bigint AS households_with_members,
                COALESCE(SUM(persons), 0)::bigint AS persons,
                COUNT(*) FILTER (WHERE status_hamil)::bigint AS pregnant_households,
                COUNT(*) FILTER (WHERE disability)::bigint AS disability_households,
                COUNT(*) FILTER (WHERE putus_sekolah)::bigint AS dropout_households,
                COALESCE(SUM(toddlers), 0)::bigint AS toddlers,
                COALESCE(SUM(unmarried_youth), 0)::bigint AS unmarried_youth,
                COALESCE(SUM(women_15_49), 0)::bigint AS women_15_49,
                COALESCE(SUM(elderly), 0)::bigint AS elderly
            FROM scoped_families
            GROUP BY GROUPING SETS ((), (rw))
            ORDER BY is_total DESC, rw
            "#,
        )
        .bind(rw_scope)
        .bind(toddler_cutoff)
        .bind(reference_date)
        .bind(youth_lower)
        .bind(youth_cutoff)
        .bind(wus_lower)
        .bind(wus_cutoff)
        .bind(elderly_cutoff)
        .fetch_all(&self.pool)
        .await?;

        let mut totals = None;
        let mut per_rw = BTreeMap::new();
        for row in rows {
            let counts = DashboardTotals {
                households_with_members: row.get("households_with_members"),
                persons: row.get("persons"),
                pregnant_households: row.get("pregnant_households"),
                disability_households: row.get("disability_households"),
                dropout_households: row.get("dropout_households"),
                toddlers: row.get("toddlers"),
                unmarried_youth: row.get("unmarried_youth"),
                women_15_49: row.get("women_15_49"),
                elderly: row.get("elderly"),
            };
            if row.get::<i32, _>("is_total") == 1 {
                totals = Some(counts);
            } else {
                let rw: String = row.get("rw");
                per_rw.insert(rw.clone(), DashboardRwCounts {
                    households_with_members: counts.households_with_members,
                    persons: counts.persons,
                });
            }
        }
        let totals = totals.unwrap_or(DashboardTotals {
            households_with_members: 0,
            persons: 0,
            pregnant_households: 0,
            disability_households: 0,
            dropout_households: 0,
            toddlers: 0,
            unmarried_youth: 0,
            women_15_49: 0,
            elderly: 0,
        });
        if rw_scope.is_none() {
            for rw in 1..=12 {
                per_rw.entry(format!("{rw:02}")).or_insert(DashboardRwCounts {
                    households_with_members: 0,
                    persons: 0,
                });
            }
        }
        Ok((totals, per_rw))
    }

    pub async fn query_family_report(
        &self,
        kind: FamilyReportKind,
        rw_scope: Option<&str>,
        params: &NormalizedReportParams,
        fetch_counts: bool,
        include_members: bool,
    ) -> Result<(Option<i64>, Vec<FamilyReportItem>, Option<ReportSummary>), AppError> {
        let sort_dir = if params.sort_asc { "ASC" } else { "DESC" };
        let mut rows_qb = if params.sort_by == "head" {
            let mut qb = QueryBuilder::<Postgres>::new(
                r#"
                SELECT
                    f.id,
                    f.kk,
                    f.rt,
                    f.rw,
                    f.kb,
                    f.status_hamil,
                    COALESCE(h.name, 'Tidak ditemukan') AS head
                FROM family f
                LEFT JOIN LATERAL (
                    SELECT p.name
                    FROM person p
                    WHERE p.family_id = f.kk AND p.status = 'Kepala Keluarga'
                    ORDER BY p.id
                    LIMIT 1
                ) h ON TRUE
                WHERE
                "#,
            );
            push_family_where(&mut qb, kind, rw_scope, params);
            qb.push(format!(" ORDER BY h.name {sort_dir}, f.id ASC LIMIT "));
            qb.push_bind(params.page_size);
            qb.push(" OFFSET ");
            qb.push_bind(params.offset);
            qb
        } else {
            let (f_sort_col, p_sort_col) = match params.sort_by.as_str() {
                "rt" => ("f.rt", "page.rt"),
                "rw" => ("f.rw", "page.rw"),
                "kb" => ("f.kb", "page.kb"),
                _ => ("f.kk", "page.kk"),
            };
            let mut qb = QueryBuilder::<Postgres>::new(
                r#"
                WITH page AS (
                    SELECT f.id, f.kk, f.rt, f.rw, f.kb, f.status_hamil
                    FROM family f
                    WHERE
                "#,
            );
            push_family_where(&mut qb, kind, rw_scope, params);
            qb.push(format!(" ORDER BY {f_sort_col} {sort_dir}, f.id ASC LIMIT "));
            qb.push_bind(params.page_size);
            qb.push(" OFFSET ");
            qb.push_bind(params.offset);
            qb.push(format!(
                r#"
                )
                SELECT
                    page.id,
                    page.kk,
                    page.rt,
                    page.rw,
                    page.kb,
                    page.status_hamil,
                    COALESCE(h.name, 'Tidak ditemukan') AS head
                FROM page
                LEFT JOIN LATERAL (
                    SELECT p.name
                    FROM person p
                    WHERE p.family_id = page.kk AND p.status = 'Kepala Keluarga'
                    ORDER BY p.id
                    LIMIT 1
                ) h ON TRUE
                ORDER BY {p_sort_col} {sort_dir}, page.id ASC
                "#
            ));
            qb
        };

        let rows = rows_qb.build().fetch_all(&self.pool).await?;

        let mut items: Vec<FamilyReportItem> = rows
            .iter()
            .map(|r| {
                let kk: String = r.get("kk");
                FamilyReportItem {
                    id: r.get("id"),
                    kk: kk.trim().to_string(),
                    head: r.get("head"),
                    rt: r.get("rt"),
                    rw: r.get("rw"),
                    kb: r.get("kb"),
                    status_hamil: r.get("status_hamil"),
                    members: None,
                }
            })
            .collect();

        if include_members && kind == FamilyReportKind::AllData && !items.is_empty() {
            let kks: Vec<String> = items.iter().map(|item| item.kk.clone()).collect();
            let member_rows = sqlx::query(
                r#"
                SELECT
                    id, family_id, name, status, dob, gender, disability, pendidikan, menikah, pekerjaan
                FROM person
                WHERE family_id = ANY($1)
                ORDER BY family_id, id
                "#,
            )
            .bind(&kks)
            .fetch_all(&self.pool)
            .await?;

            let mut grouped: HashMap<String, Vec<FamilyMemberSummary>> = HashMap::new();
            for r in member_rows {
                let fam_kk: String = r.get("family_id");
                grouped
                    .entry(fam_kk.trim().to_string())
                    .or_default()
                    .push(FamilyMemberSummary {
                        id: r.get("id"),
                        name: r.get("name"),
                        status: r.get("status"),
                        dob: r.get("dob"),
                        gender: r.get("gender"),
                        disability: r.get("disability"),
                        pendidikan: r.get("pendidikan"),
                        menikah: r.get("menikah"),
                        pekerjaan: r.get("pekerjaan"),
                    });
            }

            for item in &mut items {
                item.members = Some(grouped.remove(&item.kk).unwrap_or_default());
            }
        }

        if fetch_counts {
            let (filtered_total, summary) =
                self.query_family_summary(kind, rw_scope, params).await?;
            Ok((Some(filtered_total), items, Some(summary)))
        } else {
            Ok((None, items, None))
        }
    }

    async fn query_family_summary(
        &self,
        kind: FamilyReportKind,
        rw_scope: Option<&str>,
        params: &NormalizedReportParams,
    ) -> Result<(i64, ReportSummary), AppError> {
        let mut conn = self.pool.acquire().await?;
        self.query_family_summary_conn(kind, rw_scope, params, &mut conn)
            .await
    }

    async fn query_family_summary_conn(
        &self,
        kind: FamilyReportKind,
        rw_scope: Option<&str>,
        params: &NormalizedReportParams,
        conn: &mut PgConnection,
    ) -> Result<(i64, ReportSummary), AppError> {
        if kind == FamilyReportKind::KelompokKb {
            let mut qb = QueryBuilder::<Postgres>::new(
                "SELECT f.kb, COUNT(*)::bigint AS cnt FROM family f WHERE ",
            );
            push_family_where(&mut qb, kind, rw_scope, params);
            qb.push(" GROUP BY f.kb");

            let rows = qb.build().fetch_all(&mut *conn).await?;
            let mut per_kb: BTreeMap<String, i64> = KB_METHODS
                .iter()
                .map(|m| ((*m).to_string(), 0i64))
                .collect();
            let mut tanpa_kb = 0i64;
            let mut total = 0i64;

            for r in rows {
                let kb: String = r.get("kb");
                let cnt: i64 = r.get("cnt");
                total += cnt;
                if kb == KB_NONE {
                    tanpa_kb += cnt;
                } else if let Some(entry) = per_kb.get_mut(&kb) {
                    *entry += cnt;
                } else {
                    per_kb.insert(kb, cnt);
                }
            }

            return Ok((
                total,
                ReportSummary {
                    unit: "kk".to_string(),
                    total,
                    per_rw: None,
                    per_kb: Some(per_kb),
                    tanpa_kb: Some(tanpa_kb),
                },
            ));
        }

        if kind == FamilyReportKind::AllData {
            let mut qb = QueryBuilder::<Postgres>::new(
                "SELECT f.rw, COUNT(DISTINCT f.id)::bigint AS fam_cnt, COUNT(p.id)::bigint AS cnt FROM family f JOIN person p ON p.family_id = f.kk WHERE ",
            );
            push_family_where(&mut qb, kind, rw_scope, params);
            qb.push(" GROUP BY f.rw ORDER BY f.rw");

            let rows = qb.build().fetch_all(&mut *conn).await?;
            let filtered_total: i64 = rows.iter().map(|r| r.get::<i64, _>("fam_cnt")).sum();
            let summary = build_rw_summary("orang", rw_scope.is_none(), rows);
            return Ok((filtered_total, summary));
        }

        let mut qb = QueryBuilder::<Postgres>::new(
            "SELECT f.rw, COUNT(*)::bigint AS cnt FROM family f WHERE ",
        );
        push_family_where(&mut qb, kind, rw_scope, params);
        qb.push(" GROUP BY f.rw ORDER BY f.rw");

        let rows = qb.build().fetch_all(&mut *conn).await?;
        let summary = build_rw_summary("kk", rw_scope.is_none(), rows);
        Ok((summary.total, summary))
    }

    pub async fn query_person_report(
        &self,
        kind: PersonReportKind,
        rw_scope: Option<&str>,
        params: &NormalizedReportParams,
        fetch_counts: bool,
    ) -> Result<(Option<i64>, Vec<PersonReportItem>, Option<ReportSummary>), AppError> {
        let mut rows_qb = QueryBuilder::<Postgres>::new(
            r#"
            SELECT
                p.id,
                p.name,
                p.dob,
                p.gender,
                p.disability,
                p.pendidikan,
                p.status,
                p.menikah,
                f.rw,
                f.rt
            FROM person p
            JOIN family f ON f.kk = p.family_id
            WHERE
            "#,
        );
        push_person_where(&mut rows_qb, kind, rw_scope, params);

        let sort_col = match params.sort_by.as_str() {
            "dob" => "p.dob",
            "gender" => "p.gender",
            "disability" => "p.disability",
            "pendidikan" => "p.pendidikan",
            "rw" => "f.rw",
            "rt" => "f.rt",
            _ => "p.name",
        };
        let sort_dir = if params.sort_asc { "ASC" } else { "DESC" };
        rows_qb.push(format!(" ORDER BY {sort_col} {sort_dir}, p.id ASC LIMIT "));
        rows_qb.push_bind(params.page_size);
        rows_qb.push(" OFFSET ");
        rows_qb.push_bind(params.offset);

        let rows = rows_qb.build().fetch_all(&self.pool).await?;
        let items: Vec<PersonReportItem> = rows
            .iter()
            .map(|r| PersonReportItem {
                id: r.get("id"),
                name: r.get("name"),
                dob: r.get("dob"),
                gender: r.get("gender"),
                disability: r.get("disability"),
                pendidikan: r.get("pendidikan"),
                status: r.get("status"),
                menikah: r.get("menikah"),
                rw: r.get("rw"),
                rt: r.get("rt"),
            })
            .collect();

        if fetch_counts {
            let mut sum_qb = QueryBuilder::<Postgres>::new(
                "SELECT f.rw, COUNT(*)::bigint AS cnt FROM person p JOIN family f ON f.kk = p.family_id WHERE ",
            );
            push_person_where(&mut sum_qb, kind, rw_scope, params);
            sum_qb.push(" GROUP BY f.rw ORDER BY f.rw");
            let sum_rows = sum_qb.build().fetch_all(&self.pool).await?;
            let summary = build_rw_summary("orang", rw_scope.is_none(), sum_rows);
            Ok((Some(summary.total), items, Some(summary)))
        } else {
            Ok((None, items, None))
        }
    }

    pub async fn export_family_report(
        &self,
        kind: FamilyReportKind,
        rw_scope: Option<&str>,
        params: &NormalizedReportParams,
    ) -> Result<(ReportSummary, Vec<ExportFamilyRow>, Option<Vec<ExportMemberRow>>), AppError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *tx)
            .await?;
        let (filtered_total, summary) = self
            .query_family_summary_conn(kind, rw_scope, params, &mut tx)
            .await?;
        let estimated_cells = filtered_total
            .saturating_mul(10)
            .saturating_add(if kind == FamilyReportKind::AllData {
                summary.total.saturating_mul(12)
            } else {
                0
            });
        if filtered_total > MAX_EXPORT_ROWS
            || (kind == FamilyReportKind::AllData
                && filtered_total.saturating_add(summary.total) > MAX_EXPORT_ROWS)
            || estimated_cells > MAX_EXPORT_WORK_CELLS
        {
            return Err(AppError::BadRequest(format!(
                "Beban ekspor melebihi batas {MAX_EXPORT_ROWS} baris atau {MAX_EXPORT_WORK_CELLS} sel. Persempit filter dan coba lagi."
            )));
        }

        let sort_dir = if params.sort_asc { "ASC" } else { "DESC" };
        let mut rows_qb = if params.sort_by == "head" {
            let mut qb = QueryBuilder::<Postgres>::new(
                r#"
                SELECT
                    f.kk,
                    f.rt,
                    f.rw,
                    f.address,
                    f.kb,
                    f.status_hamil,
                    f.disability,
                    f.putus_sekolah,
                    COALESCE(h.name, 'Tidak ditemukan') AS head,
                    (SELECT COUNT(*)::bigint FROM person pm WHERE pm.family_id = f.kk) AS member_count
                FROM family f
                LEFT JOIN LATERAL (
                    SELECT p.name
                    FROM person p
                    WHERE p.family_id = f.kk AND p.status = 'Kepala Keluarga'
                    ORDER BY p.id
                    LIMIT 1
                ) h ON TRUE
                WHERE
                "#,
            );
            push_family_where(&mut qb, kind, rw_scope, params);
            qb.push(format!(" ORDER BY h.name {sort_dir}, f.id ASC LIMIT "));
            qb.push_bind(MAX_EXPORT_ROWS);
            qb
        } else {
            let (f_sort_col, p_sort_col) = match params.sort_by.as_str() {
                "rt" => ("f.rt", "page.rt"),
                "rw" => ("f.rw", "page.rw"),
                "kb" => ("f.kb", "page.kb"),
                _ => ("f.kk", "page.kk"),
            };
            let mut qb = QueryBuilder::<Postgres>::new(
                r#"
                WITH page AS (
                    SELECT f.id, f.kk, f.rt, f.rw, f.address, f.kb, f.status_hamil, f.disability, f.putus_sekolah
                    FROM family f
                    WHERE
                "#,
            );
            push_family_where(&mut qb, kind, rw_scope, params);
            qb.push(format!(" ORDER BY {f_sort_col} {sort_dir}, f.id ASC LIMIT "));
            qb.push_bind(MAX_EXPORT_ROWS);
            qb.push(format!(
                r#"
                )
                SELECT
                    page.kk,
                    page.rt,
                    page.rw,
                    page.address,
                    page.kb,
                    page.status_hamil,
                    page.disability,
                    page.putus_sekolah,
                    COALESCE(h.name, 'Tidak ditemukan') AS head,
                    (SELECT COUNT(*)::bigint FROM person pm WHERE pm.family_id = page.kk) AS member_count
                FROM page
                LEFT JOIN LATERAL (
                    SELECT p.name
                    FROM person p
                    WHERE p.family_id = page.kk AND p.status = 'Kepala Keluarga'
                    ORDER BY p.id
                    LIMIT 1
                ) h ON TRUE
                ORDER BY {p_sort_col} {sort_dir}, page.id ASC
                "#
            ));
            qb
        };

        let rows = rows_qb.build().fetch_all(&mut *tx).await?;
        let families: Vec<ExportFamilyRow> = rows
            .iter()
            .map(|r| ExportFamilyRow {
                kk: r.get::<String, _>("kk").trim().to_string(),
                head: r.get("head"),
                rt: r.get("rt"),
                rw: r.get("rw"),
                address: r.get("address"),
                kb: r.get("kb"),
                status_hamil: r.get("status_hamil"),
                disability: r.get("disability"),
                putus_sekolah: r.get("putus_sekolah"),
                member_count: r.get("member_count"),
            })
            .collect();

        let members = if kind == FamilyReportKind::AllData {
            if families.is_empty() {
                Some(Vec::new())
            } else {
                let kks: Vec<String> = families.iter().map(|f| f.kk.clone()).collect();
                let member_rows = sqlx::query(
                    r#"
                    SELECT
                        p.family_id AS kk,
                        f.rt,
                        f.rw,
                        p.name,
                        p.nik,
                        p.dob,
                        p.gender,
                        p.status,
                        p.menikah,
                        p.pendidikan,
                        p.disability,
                        p.pekerjaan
                    FROM person p
                    JOIN family f ON f.kk = p.family_id
                    WHERE p.family_id = ANY($1)
                      AND ($2::text IS NULL OR f.rw = $2)
                    ORDER BY f.rw ASC, f.rt ASC, p.family_id ASC, p.id ASC
                    LIMIT $3
                    "#,
                )
                .bind(&kks)
                .bind(rw_scope)
                .bind(MAX_EXPORT_ROWS)
                .fetch_all(&mut *tx)
                .await?;

                Some(
                    member_rows
                        .iter()
                        .map(|r| ExportMemberRow {
                            kk: r.get::<String, _>("kk").trim().to_string(),
                            rt: r.get("rt"),
                            rw: r.get("rw"),
                            name: r.get("name"),
                            nik: r.get::<String, _>("nik").trim().to_string(),
                            dob: r.get("dob"),
                            gender: r.get("gender"),
                            status: r.get("status"),
                            menikah: r.get("menikah"),
                            pendidikan: r.get("pendidikan"),
                            disability: r.get("disability"),
                            pekerjaan: r.get("pekerjaan"),
                        })
                        .collect(),
                )
            }
        } else {
            None
        };

        tx.commit().await?;
        Ok((summary, families, members))
    }

    pub async fn export_person_report(
        &self,
        kind: PersonReportKind,
        rw_scope: Option<&str>,
        params: &NormalizedReportParams,
    ) -> Result<(ReportSummary, Vec<ExportMemberRow>), AppError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *tx)
            .await?;
        let mut sum_qb = QueryBuilder::<Postgres>::new(
            "SELECT f.rw, COUNT(*)::bigint AS cnt FROM person p JOIN family f ON f.kk = p.family_id WHERE ",
        );
        push_person_where(&mut sum_qb, kind, rw_scope, params);
        sum_qb.push(" GROUP BY f.rw ORDER BY f.rw");
        let sum_rows = sum_qb.build().fetch_all(&mut *tx).await?;
        let summary = build_rw_summary("orang", rw_scope.is_none(), sum_rows);

        if summary.total > MAX_EXPORT_ROWS {
            return Err(AppError::BadRequest(format!(
                "Jumlah data ekspor melebihi batas {MAX_EXPORT_ROWS} baris. Gunakan filter RW atau pencarian."
            )));
        }

        let mut rows_qb = QueryBuilder::<Postgres>::new(
            r#"
            SELECT
                p.family_id AS kk,
                f.rt,
                f.rw,
                p.name,
                p.nik,
                p.dob,
                p.gender,
                p.status,
                p.menikah,
                p.pendidikan,
                p.disability,
                p.pekerjaan
            FROM person p
            JOIN family f ON f.kk = p.family_id
            WHERE
            "#,
        );
        push_person_where(&mut rows_qb, kind, rw_scope, params);

        let sort_col = match params.sort_by.as_str() {
            "dob" => "p.dob",
            "gender" => "p.gender",
            "disability" => "p.disability",
            "pendidikan" => "p.pendidikan",
            "rw" => "f.rw",
            "rt" => "f.rt",
            _ => "p.name",
        };
        let sort_dir = if params.sort_asc { "ASC" } else { "DESC" };
        rows_qb.push(format!(" ORDER BY {sort_col} {sort_dir}, p.id ASC LIMIT "));
        rows_qb.push_bind(MAX_EXPORT_ROWS);

        let rows = rows_qb.build().fetch_all(&mut *tx).await?;
        let persons = rows
            .iter()
            .map(|r| ExportMemberRow {
                kk: r.get::<String, _>("kk").trim().to_string(),
                rt: r.get("rt"),
                rw: r.get("rw"),
                name: r.get("name"),
                nik: r.get::<String, _>("nik").trim().to_string(),
                dob: r.get("dob"),
                gender: r.get("gender"),
                status: r.get("status"),
                menikah: r.get("menikah"),
                pendidikan: r.get("pendidikan"),
                disability: r.get("disability"),
                pekerjaan: r.get("pekerjaan"),
            })
            .collect();

        tx.commit().await?;
        Ok((summary, persons))
    }
}

fn push_family_where<'a>(
    qb: &mut QueryBuilder<'a, Postgres>,
    kind: FamilyReportKind,
    rw_scope: Option<&'a str>,
    params: &'a NormalizedReportParams,
) {
    let ref_date = params.reference_date;
    match kind {
        FamilyReportKind::AllData => {
            qb.push("EXISTS (SELECT 1 FROM person p WHERE p.family_id = f.kk)");
        }
        FamilyReportKind::Pus => {
            let upper = sub_years(ref_date, 15);
            let lower = sub_years(ref_date, 50);
            qb.push("EXISTS (SELECT 1 FROM person p WHERE p.family_id = f.kk AND p.status = 'Istri' AND p.dob <= ");
            qb.push_bind(upper);
            qb.push(" AND p.dob > ");
            qb.push_bind(lower);
            qb.push(")");
        }
        FamilyReportKind::IbuHamil => {
            qb.push("f.status_hamil = TRUE");
        }
        FamilyReportKind::Balita => {
            let lower = sub_years(ref_date, 5);
            qb.push("EXISTS (SELECT 1 FROM person p WHERE p.family_id = f.kk AND p.dob > ");
            qb.push_bind(lower);
            qb.push(" AND p.dob <= ");
            qb.push_bind(ref_date);
            qb.push(")");
        }
        FamilyReportKind::Remaja => {
            let upper = sub_years(ref_date, 10);
            let lower = sub_years(ref_date, 25);
            qb.push("EXISTS (SELECT 1 FROM person p WHERE p.family_id = f.kk AND p.menikah = 'Belum Menikah' AND p.dob <= ");
            qb.push_bind(upper);
            qb.push(" AND p.dob > ");
            qb.push_bind(lower);
            qb.push(")");
        }
        FamilyReportKind::Lansia => {
            let upper = sub_years(ref_date, 60);
            qb.push("EXISTS (SELECT 1 FROM person p WHERE p.family_id = f.kk AND p.dob <= ");
            qb.push_bind(upper);
            qb.push(")");
        }
        FamilyReportKind::KelompokKb => {
            qb.push("TRUE");
        }
        FamilyReportKind::KeluargaDisabilitas => {
            qb.push("f.disability = TRUE");
        }
        FamilyReportKind::KeluargaPutusSekolah => {
            qb.push("f.putus_sekolah = TRUE");
        }
    }

    if let Some(rw) = rw_scope {
        qb.push(" AND f.rw = ");
        qb.push_bind(rw);
    }
    if let Some(rw) = params.rw_filter.as_deref() {
        qb.push(" AND f.rw = ");
        qb.push_bind(rw);
    }
    if let Some(rt) = params.rt_filter.as_deref() {
        qb.push(" AND f.rt = ");
        qb.push_bind(rt);
    }
    if let Some(kb) = params.kb_filter.as_deref() {
        qb.push(" AND f.kb = ");
        qb.push_bind(kb);
    }

    if let Some(search) = params.search.as_deref() {
        let pattern = format!("%{search}%");
        if search.len() == 16 && search.bytes().all(|b| b.is_ascii_digit()) {
            qb.push(" AND f.kk IN (SELECT f2.kk FROM family f2 WHERE f2.kk = ");
            qb.push_bind(search);
            qb.push(" UNION SELECT ps.family_id FROM person ps WHERE ps.name ILIKE ");
            qb.push_bind(pattern);
            qb.push(")");
        } else if search.len() > 5 {
            qb.push(" AND f.kk IN (SELECT f2.kk FROM family f2 WHERE f2.kk::text ILIKE ");
            qb.push_bind(pattern.clone());
            qb.push(" UNION SELECT ps.family_id FROM person ps WHERE ps.name ILIKE ");
            qb.push_bind(pattern);
            qb.push(")");
        } else {
            qb.push(" AND f.kk IN (SELECT f2.kk FROM family f2 WHERE f2.kk::text ILIKE ");
            qb.push_bind(pattern.clone());
            qb.push(" OR f2.rt ILIKE ");
            qb.push_bind(pattern.clone());
            qb.push(" OR f2.rw ILIKE ");
            qb.push_bind(pattern.clone());
            qb.push(" UNION SELECT ps.family_id FROM person ps WHERE ps.name ILIKE ");
            qb.push_bind(pattern);
            qb.push(")");
        }
    }
}

fn push_person_where<'a>(
    qb: &mut QueryBuilder<'a, Postgres>,
    kind: PersonReportKind,
    rw_scope: Option<&'a str>,
    params: &'a NormalizedReportParams,
) {
    let ref_date = params.reference_date;
    match kind {
        PersonReportKind::Balita => {
            let lower = sub_years(ref_date, 5);
            qb.push("p.dob > ");
            qb.push_bind(lower);
            qb.push(" AND p.dob <= ");
            qb.push_bind(ref_date);
        }
        PersonReportKind::Remaja => {
            let upper = sub_years(ref_date, 10);
            let lower = sub_years(ref_date, 25);
            qb.push("p.menikah = 'Belum Menikah' AND p.dob <= ");
            qb.push_bind(upper);
            qb.push(" AND p.dob > ");
            qb.push_bind(lower);
        }
        PersonReportKind::UsiaSubur => {
            let upper = sub_years(ref_date, 15);
            let lower = sub_years(ref_date, 50);
            qb.push("p.gender = 'Perempuan' AND p.dob <= ");
            qb.push_bind(upper);
            qb.push(" AND p.dob > ");
            qb.push_bind(lower);
        }
        PersonReportKind::Lansia => {
            let upper = sub_years(ref_date, 60);
            qb.push("p.dob <= ");
            qb.push_bind(upper);
        }
    }

    if let Some(rw) = rw_scope {
        qb.push(" AND f.rw = ");
        qb.push_bind(rw);
    }
    if let Some(rw) = params.rw_filter.as_deref() {
        qb.push(" AND f.rw = ");
        qb.push_bind(rw);
    }
    if let Some(rt) = params.rt_filter.as_deref() {
        qb.push(" AND f.rt = ");
        qb.push_bind(rt);
    }
    if let Some(kb) = params.kb_filter.as_deref() {
        qb.push(" AND f.kb = ");
        qb.push_bind(kb);
    }

    if let Some(search) = params.search.as_deref() {
        let pattern = format!("%{search}%");
        qb.push(" AND (p.name ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR p.family_id::text ILIKE ");
        qb.push_bind(pattern.clone());
        if search.len() <= 5 {
            qb.push(" OR f.rt ILIKE ");
            qb.push_bind(pattern.clone());
            qb.push(" OR f.rw ILIKE ");
            qb.push_bind(pattern.clone());
        }
        qb.push(" OR p.dob::text ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR p.gender ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR p.disability ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR p.pendidikan ILIKE ");
        qb.push_bind(pattern);
        qb.push(")");
    }
}

fn build_rw_summary(
    unit: &str,
    include_per_rw: bool,
    rows: Vec<sqlx::postgres::PgRow>,
) -> ReportSummary {
    let mut per_rw_map: BTreeMap<String, i64> = (1..=12)
        .map(|rw| (format!("{rw:02}"), 0i64))
        .collect();
    let mut total = 0i64;

    for r in rows {
        let rw: String = r.get("rw");
        let cnt: i64 = r.get("cnt");
        total += cnt;
        if let Some(entry) = per_rw_map.get_mut(&rw) {
            *entry += cnt;
        }
    }

    ReportSummary {
        unit: unit.to_string(),
        total,
        per_rw: if include_per_rw {
            Some(per_rw_map)
        } else {
            None
        },
        per_kb: None,
        tanpa_kb: None,
    }
}

pub fn sub_years(date: NaiveDate, years: u32) -> NaiveDate {
    date.checked_sub_months(Months::new(years * 12))
        .expect("date within supported range")
}
