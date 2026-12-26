use axum::Json;
use axum::extract::{Extension, Multipart, Path, Query, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;

use crate::domain::auth::AuthSession;
use crate::domain::family::{
    CreateFamilyRequest, FamilyDetail, FamilyRow, ImportPreviewResponse, PersonRow,
    UpdateFamilyRequest, UpdatePersonRequest,
};
use crate::error::AppError;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct ImportQuery {
    #[serde(default)]
    pub dry_run: bool,
}

pub async fn create_family(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Json(payload): Json<CreateFamilyRequest>,
) -> Result<(StatusCode, Json<FamilyDetail>), AppError> {
    let detail = state
        .family_service
        .create_family_manual(&actor, payload)
        .await?;
    Ok((StatusCode::CREATED, Json(detail)))
}

pub async fn get_family(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Path(id): Path<i32>,
) -> Result<Json<FamilyDetail>, AppError> {
    let detail = state.family_service.get_family_detail(&actor, id).await?;
    Ok(Json(detail))
}

pub async fn add_person(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Path(family_id): Path<i32>,
    Json(payload): Json<UpdatePersonRequest>,
) -> Result<(StatusCode, Json<PersonRow>), AppError> {
    let person = state.family_service.add_person(&actor, family_id, payload).await?;
    Ok((StatusCode::CREATED, Json(person)))
}

pub async fn update_family(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Path(id): Path<i32>,
    Json(payload): Json<UpdateFamilyRequest>,
) -> Result<Json<FamilyRow>, AppError> {
    let updated = state
        .family_service
        .update_family(&actor, id, payload)
        .await?;
    Ok(Json(updated))
}

pub async fn delete_family(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Path(id): Path<i32>,
) -> Result<StatusCode, AppError> {
    state.family_service.delete_family(&actor, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn get_person(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Path(id): Path<i32>,
) -> Result<Json<PersonRow>, AppError> {
    let person = state.family_service.get_person(&actor, id).await?;
    Ok(Json(person))
}

pub async fn update_person(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Path(id): Path<i32>,
    Json(payload): Json<UpdatePersonRequest>,
) -> Result<Json<PersonRow>, AppError> {
    let person = state
        .family_service
        .update_person(&actor, id, payload)
        .await?;
    Ok(Json(person))
}

pub async fn delete_person(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Path(id): Path<i32>,
) -> Result<StatusCode, AppError> {
    state.family_service.delete_person(&actor, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn import_excel(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Query(query): Query<ImportQuery>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<ImportPreviewResponse>), AppError> {
    let mut file_data: Option<(String, Vec<u8>)> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| AppError::BadRequest("Multipart tidak valid.".to_string()))?
    {
        if field.name() == Some("file") {
            let filename = field.file_name().unwrap_or("upload.xlsx").to_string();
            let bytes = field
                .bytes()
                .await
                .map_err(|_| AppError::BadRequest("Gagal membaca berkas.".to_string()))?;
            file_data = Some((filename, bytes.to_vec()));
            break;
        }
    }

    let (filename, bytes) = file_data
        .ok_or_else(|| AppError::BadRequest("Pilih berkas Excel pada field 'file'.".to_string()))?;

    let result = state
        .family_service
        .import_excel(&actor, &filename, bytes, query.dry_run)
        .await?;

    let status = if result.committed {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((status, Json(result)))
}

pub async fn download_template(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthSession>,
    Path(filename): Path<String>,
) -> Result<Response, AppError> {
    let (safe_name, bytes) = state
        .template_service
        .read_template(&actor, &filename)
        .await?;

    let disposition = format!("attachment; filename=\"{safe_name}\"");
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
