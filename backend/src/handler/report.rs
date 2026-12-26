use axum::Json;
use axum::extract::{Extension, Path, Query, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};

use crate::domain::auth::AuthSession;
use crate::domain::report::{
    DashboardQuery, ExportQuery, FamilyReportItem, FamilyReportKind, PersonReportItem,
    PersonReportKind, ReportQuery, ReportResponse,
};
use crate::error::AppError;
use crate::state::AppState;

pub async fn dashboard_summary(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Query(query): Query<DashboardQuery>,
) -> Result<Response, AppError> {
    let summary = state
        .report_service
        .get_dashboard_summary(&actor, query)
        .await?;
    let mut response = Json(summary).into_response();
    response.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    Ok(response)
}

async fn family_report(
    state: AppState,
    actor: AuthSession,
    kind: FamilyReportKind,
    query: ReportQuery,
) -> Result<Json<ReportResponse<FamilyReportItem>>, AppError> {
    let report = state
        .report_service
        .get_family_report(&actor, kind, query)
        .await?;
    Ok(Json(report))
}

async fn person_report(
    state: AppState,
    actor: AuthSession,
    kind: PersonReportKind,
    query: ReportQuery,
) -> Result<Json<ReportResponse<PersonReportItem>>, AppError> {
    let report = state
        .report_service
        .get_person_report(&actor, kind, query)
        .await?;
    Ok(Json(report))
}

pub async fn all_data(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Query(query): Query<ReportQuery>,
) -> Result<Json<ReportResponse<FamilyReportItem>>, AppError> {
    family_report(state, actor, FamilyReportKind::AllData, query).await
}

pub async fn pus(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Query(query): Query<ReportQuery>,
) -> Result<Json<ReportResponse<FamilyReportItem>>, AppError> {
    family_report(state, actor, FamilyReportKind::Pus, query).await
}

pub async fn ibu_hamil(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Query(query): Query<ReportQuery>,
) -> Result<Json<ReportResponse<FamilyReportItem>>, AppError> {
    family_report(state, actor, FamilyReportKind::IbuHamil, query).await
}

pub async fn balita(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Query(query): Query<ReportQuery>,
) -> Result<Json<ReportResponse<FamilyReportItem>>, AppError> {
    family_report(state, actor, FamilyReportKind::Balita, query).await
}

pub async fn remaja(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Query(query): Query<ReportQuery>,
) -> Result<Json<ReportResponse<FamilyReportItem>>, AppError> {
    family_report(state, actor, FamilyReportKind::Remaja, query).await
}

pub async fn lansia(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Query(query): Query<ReportQuery>,
) -> Result<Json<ReportResponse<FamilyReportItem>>, AppError> {
    family_report(state, actor, FamilyReportKind::Lansia, query).await
}

pub async fn kelompok_kb(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Query(query): Query<ReportQuery>,
) -> Result<Json<ReportResponse<FamilyReportItem>>, AppError> {
    family_report(state, actor, FamilyReportKind::KelompokKb, query).await
}

pub async fn keluarga_disabilitas(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Query(query): Query<ReportQuery>,
) -> Result<Json<ReportResponse<FamilyReportItem>>, AppError> {
    family_report(state, actor, FamilyReportKind::KeluargaDisabilitas, query).await
}

pub async fn keluarga_putus_sekolah(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Query(query): Query<ReportQuery>,
) -> Result<Json<ReportResponse<FamilyReportItem>>, AppError> {
    family_report(state, actor, FamilyReportKind::KeluargaPutusSekolah, query).await
}

pub async fn kelompok_balita(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Query(query): Query<ReportQuery>,
) -> Result<Json<ReportResponse<PersonReportItem>>, AppError> {
    person_report(state, actor, PersonReportKind::Balita, query).await
}

pub async fn kelompok_remaja(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Query(query): Query<ReportQuery>,
) -> Result<Json<ReportResponse<PersonReportItem>>, AppError> {
    person_report(state, actor, PersonReportKind::Remaja, query).await
}

pub async fn kelompok_usia_subur(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Query(query): Query<ReportQuery>,
) -> Result<Json<ReportResponse<PersonReportItem>>, AppError> {
    person_report(state, actor, PersonReportKind::UsiaSubur, query).await
}

pub async fn kelompok_usia_lansia(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Query(query): Query<ReportQuery>,
) -> Result<Json<ReportResponse<PersonReportItem>>, AppError> {
    person_report(state, actor, PersonReportKind::Lansia, query).await
}

pub async fn export_report(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Path(report): Path<String>,
    Query(query): Query<ExportQuery>,
) -> Result<Response, AppError> {
    let format = query.format.as_deref().unwrap_or("xlsx").trim().to_ascii_lowercase();
    let (filename, bytes, content_type) = match format.as_str() {
        "xlsx" => {
            let (filename, bytes) = state
                .export_service
                .export_report_xlsx(&actor, &report, query)
                .await?;
            (
                filename,
                bytes,
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            )
        }
        "csv" if report.ends_with(".xlsx") => {
            return Err(AppError::BadRequest(
                "Format csv tidak dapat digunakan bersama ekstensi .xlsx.".to_string(),
            ));
        }
        "csv" => {
            let (filename, bytes) = state
                .export_service
                .export_report_csv(&actor, &report, query)
                .await?;
            (filename, bytes, "text/csv; charset=utf-8")
        }
        _ => {
            return Err(AppError::BadRequest(
                "Format ekspor tidak dikenal. Gunakan xlsx atau csv.".to_string(),
            ));
        }
    };

    let disposition = format!("attachment; filename=\"{filename}\"");
    let mut response = (StatusCode::OK, bytes).into_response();
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
    response.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    response.headers_mut().insert(
        CONTENT_DISPOSITION,
        HeaderValue::from_str(&disposition).expect("valid content-disposition"),
    );
    Ok(response)
}
