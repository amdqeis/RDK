use axum::Json;
use axum::extract::{Extension, Path, Query, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};

use crate::domain::auth::AuthSession;
use crate::domain::report::{
    ExportQuery, FamilyReportItem, FamilyReportKind, PersonReportItem, PersonReportKind,
    ReportQuery, ReportResponse,
};
use crate::error::AppError;
use crate::state::AppState;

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
    let (filename, bytes) = state
        .export_service
        .export_report_xlsx(&actor, &report, query)
        .await?;

    let disposition = format!("attachment; filename=\"{filename}\"");
    let mut response = (StatusCode::OK, bytes).into_response();
    response.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_static(
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        ),
    );
    response.headers_mut().insert(
        CONTENT_DISPOSITION,
        HeaderValue::from_str(&disposition).expect("valid content-disposition"),
    );
    Ok(response)
}
