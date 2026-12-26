use rust_xlsxwriter::{Format, Workbook, Worksheet, XlsxError};
use std::io::{Cursor, Seek, SeekFrom, Write};
use std::sync::Arc;
use tokio::sync::Semaphore;

use crate::domain::auth::AuthSession;
use crate::domain::enums::{KB_METHODS, KB_NONE};
use crate::domain::report::{
    ExportFamilyRow, ExportMemberRow, ExportQuery, NormalizedReportParams, ReportQuery,
    ReportSummary, ReportTarget,
};
use crate::error::AppError;
use crate::repository::report_repo::{MAX_EXPORT_ROWS, ReportRepo};
use crate::service::report_service::{apply_scope_filters, normalize_params};

#[derive(Clone)]
pub struct ExportService {
    repo: ReportRepo,
    export_permits: Arc<Semaphore>,
}

impl ExportService {
    pub fn new(repo: ReportRepo) -> Self {
        Self {
            repo,
            export_permits: Arc::new(Semaphore::new(1)),
        }
    }

    pub async fn export_report_csv(
        &self,
        actor: &AuthSession,
        report_param: &str,
        query: ExportQuery,
    ) -> Result<(String, Vec<u8>), AppError> {
        let _permit = self
            .export_permits
            .acquire()
            .await
            .map_err(|_| AppError::Internal("CSV export limiter is closed.".to_string()))?;
        let target = ReportTarget::parse_slug(report_param)
            .ok_or_else(|| AppError::NotFound("Laporan tidak ditemukan.".to_string()))?;
        let mut params = normalize_params(ReportQuery {
            page: 1,
            page_size: 1,
            search: query.search,
            sort_by: query.sort_by,
            sort_dir: query.sort_dir,
            reference_date: query.reference_date,
            rw: query.rw,
            rt: query.rt,
            kb: query.kb,
        })?;
        apply_scope_filters(actor, &mut params)?;
        let rw_scope = params.rw_filter.clone().or_else(|| actor.role.rw_filter());
        params.page_size = MAX_EXPORT_ROWS + 1;
        params.offset = 0;

        let values = match target {
            ReportTarget::Family(kind) => {
                let rows = self
                    .repo
                    .csv_family_rows(kind, actor.role.rw_filter().as_deref(), &params)
                    .await?;
                if rows.len() as i64 > MAX_EXPORT_ROWS {
                    return Err(export_too_large());
                }
                build_family_csv(&rows)?
            }
            ReportTarget::Person(kind) => {
                let rows = self
                    .repo
                    .csv_person_rows(kind, actor.role.rw_filter().as_deref(), &params)
                    .await?;
                if rows.len() as i64 > MAX_EXPORT_ROWS {
                    return Err(export_too_large());
                }
                build_person_csv(&rows)?
            }
        };
        if values.len() > MAX_EXPORT_BYTES {
            return Err(export_too_large());
        }
        let scope_file_tag = rw_scope
            .as_deref()
            .map(|rw| format!("RW{rw}"))
            .unwrap_or_else(|| "SemuaRW".to_string());
        let filename = format!(
            "RDK_{}_{}_{}.csv",
            target.slug(),
            scope_file_tag,
            params.reference_date.format("%Y-%m-%d")
        );
        Ok((filename, values))
    }

    pub async fn export_report_xlsx(
        &self,
        actor: &AuthSession,
        report_param: &str,
        query: ExportQuery,
    ) -> Result<(String, Vec<u8>), AppError> {
        let permit = self
            .export_permits
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| AppError::Internal("Export limiter is closed.".to_string()))?;
        let target = ReportTarget::parse_slug(report_param)
            .ok_or_else(|| AppError::NotFound("Laporan tidak ditemukan.".to_string()))?;

        let mut params = normalize_params(ReportQuery {
            page: 1,
            page_size: 1,
            search: query.search,
            sort_by: query.sort_by,
            sort_dir: query.sort_dir,
            reference_date: query.reference_date,
            rw: query.rw,
            rt: query.rt,
            kb: query.kb,
        })?;
        apply_scope_filters(actor, &mut params)?;
        let rw_scope = params.rw_filter.clone().or_else(|| actor.role.rw_filter());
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
                    .export_family_report(kind, actor.role.rw_filter().as_deref(), &params)
                    .await?;
                tokio::task::spawn_blocking(move || {
                    let _permit = permit;
                    build_family_workbook(target, &wilayah_display, &params, &summary, &families, members.as_deref())
                })
                .await
                .map_err(|err| AppError::Internal(err.to_string()))??
            }
            ReportTarget::Person(kind) => {
                let (summary, persons) = self
                    .repo
                    .export_person_report(kind, actor.role.rw_filter().as_deref(), &params)
                    .await?;
                tokio::task::spawn_blocking(move || {
                    let _permit = permit;
                    build_person_workbook(target, &wilayah_display, &params, &summary, &persons)
                })
                .await
                .map_err(|err| AppError::Internal(err.to_string()))??
            }
        };
        if bytes.len() > MAX_EXPORT_BYTES {
            return Err(export_too_large());
        }

        Ok((filename, bytes))
    }
}

const MAX_EXPORT_BYTES: usize = 32 * 1024 * 1024;
const EXPORT_BYTE_BUDGET_MARKER: &str = "rdk_export_byte_budget_exceeded";

fn export_too_large() -> AppError {
    AppError::BadRequest(format!(
        "Ekspor melebihi batas 100000 baris atau {} MiB. Persempit filter dan coba lagi.",
        MAX_EXPORT_BYTES / (1024 * 1024)
    ))
}

struct BoundedCursor {
    cursor: Cursor<Vec<u8>>,
}

impl BoundedCursor {
    fn new() -> Self {
        Self {
            cursor: Cursor::new(Vec::new()),
        }
    }

    fn into_inner(self) -> Vec<u8> {
        self.cursor.into_inner()
    }
}

impl Write for BoundedCursor {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        let end = (self.cursor.position() as usize).saturating_add(buffer.len());
        if end > MAX_EXPORT_BYTES {
            return Err(std::io::Error::other(EXPORT_BYTE_BUDGET_MARKER));
        }
        self.cursor.write(buffer)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.cursor.flush()
    }
}

impl Seek for BoundedCursor {
    fn seek(&mut self, position: SeekFrom) -> std::io::Result<u64> {
        let previous = self.cursor.position();
        let next = self.cursor.seek(position)?;
        if next as usize > MAX_EXPORT_BYTES {
            self.cursor.set_position(previous);
            return Err(std::io::Error::other(EXPORT_BYTE_BUDGET_MARKER));
        }
        Ok(next)
    }
}

fn save_workbook(workbook: &mut Workbook) -> Result<Vec<u8>, AppError> {
    let mut output = BoundedCursor::new();
    match workbook.save_to_writer(&mut output) {
        Ok(()) => Ok(output.into_inner()),
        Err(err) if err.to_string().contains(EXPORT_BYTE_BUDGET_MARKER) => {
            Err(export_too_large())
        }
        Err(err) => Err(map_xlsx_err(err)),
    }
}

fn append_csv_record(output: &mut Vec<u8>, fields: &[String]) -> Result<(), AppError> {
    let mut record = String::new();
    for (index, field) in fields.iter().enumerate() {
        if index > 0 {
            record.push(',');
        }
        let formula = field
            .chars()
            .find(|character| !character.is_whitespace() && !character.is_control())
            .is_some_and(|character| matches!(character, '=' | '+' | '-' | '@'));
        let safe_value = if formula {
            format!("'{field}")
        } else {
            field.clone()
        };
        record.push('"');
        for character in safe_value.chars() {
            if character == '"' {
                record.push('"');
            }
            record.push(character);
        }
        record.push('"');
    }
    record.push_str("\r\n");
    if output.len().saturating_add(record.len()) > MAX_EXPORT_BYTES {
        return Err(export_too_large());
    }
    output.extend_from_slice(record.as_bytes());
    Ok(())
}

fn build_family_csv(rows: &[crate::domain::report::FamilyReportItem]) -> Result<Vec<u8>, AppError> {
    let mut output = b"\xEF\xBB\xBF".to_vec();
    append_csv_record(
        &mut output,
        &[
            "id".to_string(),
            "kk".to_string(),
            "head".to_string(),
            "rt".to_string(),
            "rw".to_string(),
            "kb".to_string(),
            "status_hamil".to_string(),
        ],
    )?;
    for row in rows {
        append_csv_record(
            &mut output,
            &[
                row.id.to_string(),
                row.kk.clone(),
                row.head.clone(),
                row.rt.clone(),
                row.rw.clone(),
                row.kb.clone(),
                if row.status_hamil { "Ya" } else { "Tidak" }.to_string(),
            ],
        )?;
    }
    Ok(output)
}

fn build_person_csv(rows: &[crate::domain::report::PersonReportItem]) -> Result<Vec<u8>, AppError> {
    let mut output = b"\xEF\xBB\xBF".to_vec();
    append_csv_record(
        &mut output,
        &[
            "id".to_string(),
            "name".to_string(),
            "dob".to_string(),
            "gender".to_string(),
            "disability".to_string(),
            "pendidikan".to_string(),
            "status".to_string(),
            "menikah".to_string(),
            "rw".to_string(),
            "rt".to_string(),
        ],
    )?;
    for row in rows {
        append_csv_record(
            &mut output,
            &[
                row.id.to_string(),
                row.name.clone(),
                row.dob.format("%Y-%m-%d").to_string(),
                row.gender.clone(),
                row.disability.clone(),
                row.pendidikan.clone(),
                row.status.clone(),
                row.menikah.clone(),
                row.rw.clone(),
                row.rt.clone(),
            ],
        )?;
    }
    Ok(output)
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

    save_workbook(&mut workbook)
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

    save_workbook(&mut workbook)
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
