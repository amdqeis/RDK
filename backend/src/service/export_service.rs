use rust_xlsxwriter::{Format, Workbook, Worksheet, XlsxError};

use crate::domain::auth::AuthSession;
use crate::domain::enums::{KB_METHODS, KB_NONE, normalize_rw};
use crate::domain::report::{
    ExportFamilyRow, ExportMemberRow, ExportQuery, NormalizedReportParams, ReportQuery,
    ReportSummary, ReportTarget,
};
use crate::error::AppError;
use crate::repository::report_repo::{MAX_EXPORT_ROWS, ReportRepo};
use crate::service::report_service::normalize_params;

#[derive(Clone)]
pub struct ExportService {
    repo: ReportRepo,
}

impl ExportService {
    pub fn new(repo: ReportRepo) -> Self {
        Self { repo }
    }

    pub async fn export_report_xlsx(
        &self,
        actor: &AuthSession,
        report_param: &str,
        query: ExportQuery,
    ) -> Result<(String, Vec<u8>), AppError> {
        let target = ReportTarget::parse_slug(report_param)
            .ok_or_else(|| AppError::NotFound("Laporan tidak ditemukan.".to_string()))?;

        let requested_rw = query
            .rw
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let rw_scope = if let Some(raw_rw) = requested_rw {
            let norm_rw = normalize_rw(raw_rw)?;
            if !actor.role.can_access_rw(&norm_rw) {
                return Err(AppError::Forbidden(
                    "Anda tidak memiliki akses ke wilayah RW tersebut.".to_string(),
                ));
            }
            Some(norm_rw)
        } else {
            actor.role.rw_filter()
        };

        let mut params = normalize_params(ReportQuery {
            page: 1,
            page_size: 1,
            search: query.search,
            sort_by: query.sort_by,
            sort_dir: query.sort_dir,
            reference_date: query.reference_date,
        })?;
        params.page_size = MAX_EXPORT_ROWS;
        params.offset = 0;

        let scope_file_tag = rw_scope
            .as_deref()
            .map(|r| format!("RW{r}"))
            .unwrap_or_else(|| "SemuaRW".to_string());
        let wilayah_display = rw_scope
            .as_deref()
            .map(|r| format!("RW {r}"))
            .unwrap_or_else(|| "Semua RW (01-12)".to_string());
        let filename = format!(
            "RDK_{}_{}_{}.xlsx",
            target.slug(),
            scope_file_tag,
            params.reference_date.format("%Y-%m-%d")
        );

        let bytes = match target {
            ReportTarget::Family(kind) => {
                let (summary, families, members) = self
                    .repo
                    .export_family_report(kind, rw_scope.as_deref(), &params)
                    .await?;
                tokio::task::spawn_blocking(move || {
                    build_family_workbook(target, &wilayah_display, &params, &summary, &families, members.as_deref())
                })
                .await
                .map_err(|err| AppError::Internal(err.to_string()))??
            }
            ReportTarget::Person(kind) => {
                let (summary, persons) = self
                    .repo
                    .export_person_report(kind, rw_scope.as_deref(), &params)
                    .await?;
                tokio::task::spawn_blocking(move || {
                    build_person_workbook(target, &wilayah_display, &params, &summary, &persons)
                })
                .await
                .map_err(|err| AppError::Internal(err.to_string()))??
            }
        };

        Ok((filename, bytes))
    }
}

fn map_xlsx_err(err: XlsxError) -> AppError {
    AppError::Internal(format!("xlsx generation failed: {err}"))
}

fn build_family_workbook(
    target: ReportTarget,
    wilayah_display: &str,
    params: &NormalizedReportParams,
    summary: &ReportSummary,
    families: &[ExportFamilyRow],
    all_members: Option<&[ExportMemberRow]>,
) -> Result<Vec<u8>, AppError> {
    let mut workbook = Workbook::new();
    let bold_fmt = Format::new().set_bold();
    let text_fmt = Format::new().set_num_format("@");
    let date_fmt = Format::new().set_num_format("yyyy-mm-dd");

    write_summary_sheet(&mut workbook, target, wilayah_display, params, summary, &bold_fmt)
        .map_err(map_xlsx_err)?;

    let sheet = workbook.add_worksheet();
    sheet.set_name("Data Keluarga").map_err(map_xlsx_err)?;
    sheet.set_freeze_panes(1, 0).map_err(map_xlsx_err)?;

    let headers = [
        ("No KK", 20.0),
        ("Kepala Keluarga", 26.0),
        ("RT", 8.0),
        ("RW", 8.0),
        ("Alamat", 34.0),
        ("Metode KB", 18.0),
        ("Status Hamil", 14.0),
        ("Ada Disabilitas", 16.0),
        ("Ada Putus Sekolah", 18.0),
        ("Jumlah Anggota", 16.0),
    ];
    for (col, (label, width)) in headers.iter().enumerate() {
        let col_idx = col as u16;
        sheet
            .write_string_with_format(0, col_idx, *label, &bold_fmt)
            .map_err(map_xlsx_err)?;
        sheet.set_column_width(col_idx, *width).map_err(map_xlsx_err)?;
    }

    for (idx, fam) in families.iter().enumerate() {
        let row = (idx + 1) as u32;
        sheet
            .write_string_with_format(row, 0, &fam.kk, &text_fmt)
            .map_err(map_xlsx_err)?;
        sheet.write_string(row, 1, &fam.head).map_err(map_xlsx_err)?;
        sheet
            .write_string_with_format(row, 2, &fam.rt, &text_fmt)
            .map_err(map_xlsx_err)?;
        sheet
            .write_string_with_format(row, 3, &fam.rw, &text_fmt)
            .map_err(map_xlsx_err)?;
        sheet
            .write_string(row, 4, &fam.address)
            .map_err(map_xlsx_err)?;
        sheet.write_string(row, 5, &fam.kb).map_err(map_xlsx_err)?;
        sheet
            .write_string(row, 6, if fam.status_hamil { "Ya" } else { "Tidak" })
            .map_err(map_xlsx_err)?;
        sheet
            .write_string(row, 7, if fam.disability { "Ya" } else { "Tidak" })
            .map_err(map_xlsx_err)?;
        sheet
            .write_string(row, 8, if fam.putus_sekolah { "Ya" } else { "Tidak" })
            .map_err(map_xlsx_err)?;
        sheet
            .write_number(row, 9, fam.member_count as f64)
            .map_err(map_xlsx_err)?;
    }

    if let Some(members) = all_members {
        let m_sheet = workbook.add_worksheet();
        m_sheet.set_name("Data Anggota").map_err(map_xlsx_err)?;
        write_member_rows(
            m_sheet,
            &bold_fmt,
            &text_fmt,
            &date_fmt,
            members,
            true,
        )
        .map_err(map_xlsx_err)?;
    }

    workbook.save_to_buffer().map_err(map_xlsx_err)
}

fn build_person_workbook(
    target: ReportTarget,
    wilayah_display: &str,
    params: &NormalizedReportParams,
    summary: &ReportSummary,
    persons: &[ExportMemberRow],
) -> Result<Vec<u8>, AppError> {
    let mut workbook = Workbook::new();
    let bold_fmt = Format::new().set_bold();
    let text_fmt = Format::new().set_num_format("@");
    let date_fmt = Format::new().set_num_format("yyyy-mm-dd");

    write_summary_sheet(&mut workbook, target, wilayah_display, params, summary, &bold_fmt)
        .map_err(map_xlsx_err)?;

    let sheet = workbook.add_worksheet();
    sheet.set_name("Data Penduduk").map_err(map_xlsx_err)?;
    write_member_rows(sheet, &bold_fmt, &text_fmt, &date_fmt, persons, false)
        .map_err(map_xlsx_err)?;

    workbook.save_to_buffer().map_err(map_xlsx_err)
}

fn write_summary_sheet(
    workbook: &mut Workbook,
    target: ReportTarget,
    wilayah_display: &str,
    params: &NormalizedReportParams,
    summary: &ReportSummary,
    bold_fmt: &Format,
) -> Result<(), XlsxError> {
    let sheet = workbook.add_worksheet();
    sheet.set_name("Ringkasan")?;
    sheet.set_column_width(0, 26.0)?;
    sheet.set_column_width(1, 36.0)?;

    let ref_date_str = if target.uses_reference_date() {
        params.reference_date.format("%Y-%m-%d").to_string()
    } else {
        "-".to_string()
    };
    let search_str = params.search.as_deref().unwrap_or("-");

    let meta = [
        ("Laporan", target.title()),
        ("Wilayah", wilayah_display),
        ("Tanggal Acuan", ref_date_str.as_str()),
        ("Pencarian", search_str),
        ("Satuan Rekap", summary.unit.as_str()),
    ];
    for (row, (label, value)) in meta.iter().enumerate() {
        sheet.write_string_with_format(row as u32, 0, *label, bold_fmt)?;
        sheet.write_string(row as u32, 1, *value)?;
    }
    sheet.write_string_with_format(5, 0, "Total", bold_fmt)?;
    sheet.write_number(5, 1, summary.total as f64)?;

    if let Some(per_kb) = &summary.per_kb {
        sheet.write_string_with_format(7, 0, "Metode KB", bold_fmt)?;
        sheet.write_string_with_format(7, 1, "Jumlah KK", bold_fmt)?;
        let mut row = 8u32;
        for method in KB_METHODS {
            let count = per_kb.get(method).copied().unwrap_or(0);
            sheet.write_string(row, 0, method)?;
            sheet.write_number(row, 1, count as f64)?;
            row += 1;
        }
        sheet.write_string(row, 0, KB_NONE)?;
        sheet.write_number(row, 1, summary.tanpa_kb.unwrap_or(0) as f64)?;
        row += 1;
        sheet.write_string_with_format(row, 0, "Total", bold_fmt)?;
        sheet.write_number_with_format(row, 1, summary.total as f64, bold_fmt)?;
    } else if let Some(per_rw) = &summary.per_rw {
        sheet.write_string_with_format(7, 0, "Wilayah RW", bold_fmt)?;
        sheet.write_string_with_format(7, 1, "Jumlah", bold_fmt)?;
        let mut row = 8u32;
        for (rw, count) in per_rw {
            sheet.write_string(row, 0, format!("RW {rw}"))?;
            sheet.write_number(row, 1, *count as f64)?;
            row += 1;
        }
        sheet.write_string_with_format(row, 0, "Total", bold_fmt)?;
        sheet.write_number_with_format(row, 1, summary.total as f64, bold_fmt)?;
    }

    Ok(())
}

fn write_member_rows(
    sheet: &mut Worksheet,
    bold_fmt: &Format,
    text_fmt: &Format,
    date_fmt: &Format,
    rows: &[ExportMemberRow],
    kk_first: bool,
) -> Result<(), XlsxError> {
    sheet.set_freeze_panes(1, 0)?;

    let headers = if kk_first {
        [
            ("No KK", 20.0),
            ("RT", 8.0),
            ("RW", 8.0),
            ("Nama", 26.0),
            ("NIK", 20.0),
            ("Tanggal Lahir", 15.0),
            ("Jenis Kelamin", 14.0),
            ("Hubungan", 18.0),
            ("Status Menikah", 16.0),
            ("Pendidikan", 16.0),
            ("Disabilitas", 22.0),
            ("Pekerjaan", 24.0),
        ]
    } else {
        [
            ("Nama", 26.0),
            ("NIK", 20.0),
            ("No KK", 20.0),
            ("Tanggal Lahir", 15.0),
            ("Jenis Kelamin", 14.0),
            ("Hubungan", 18.0),
            ("Status Menikah", 16.0),
            ("Pendidikan", 16.0),
            ("Disabilitas", 22.0),
            ("Pekerjaan", 24.0),
            ("RT", 8.0),
            ("RW", 8.0),
        ]
    };

    for (col, (label, width)) in headers.iter().enumerate() {
        let col_idx = col as u16;
        sheet.write_string_with_format(0, col_idx, *label, bold_fmt)?;
        sheet.set_column_width(col_idx, *width)?;
    }

    for (idx, m) in rows.iter().enumerate() {
        let row = (idx + 1) as u32;
        if kk_first {
            sheet.write_string_with_format(row, 0, &m.kk, text_fmt)?;
            sheet.write_string_with_format(row, 1, &m.rt, text_fmt)?;
            sheet.write_string_with_format(row, 2, &m.rw, text_fmt)?;
            sheet.write_string(row, 3, &m.name)?;
            sheet.write_string_with_format(row, 4, &m.nik, text_fmt)?;
            sheet.write_with_format(row, 5, &m.dob, date_fmt)?;
            sheet.write_string(row, 6, &m.gender)?;
            sheet.write_string(row, 7, &m.status)?;
            sheet.write_string(row, 8, &m.menikah)?;
            sheet.write_string(row, 9, &m.pendidikan)?;
            sheet.write_string(row, 10, &m.disability)?;
            sheet.write_string(row, 11, &m.pekerjaan)?;
        } else {
            sheet.write_string(row, 0, &m.name)?;
            sheet.write_string_with_format(row, 1, &m.nik, text_fmt)?;
            sheet.write_string_with_format(row, 2, &m.kk, text_fmt)?;
            sheet.write_with_format(row, 3, &m.dob, date_fmt)?;
            sheet.write_string(row, 4, &m.gender)?;
            sheet.write_string(row, 5, &m.status)?;
            sheet.write_string(row, 6, &m.menikah)?;
            sheet.write_string(row, 7, &m.pendidikan)?;
            sheet.write_string(row, 8, &m.disability)?;
            sheet.write_string(row, 9, &m.pekerjaan)?;
            sheet.write_string_with_format(row, 10, &m.rt, text_fmt)?;
            sheet.write_string_with_format(row, 11, &m.rw, text_fmt)?;
        }
    }

    Ok(())
}
