use axum::extract::DefaultBodyLimit;
use axum::http::StatusCode;
use axum::routing::{any, get, post};
use axum::{Json, Router, middleware};
use serde::Serialize;

use crate::handler;
use crate::state::AppState;

#[derive(Serialize)]
struct ErrorResponse {
    error: &'static str,
}

async fn api_not_found() -> (StatusCode, Json<ErrorResponse>) {
    (
        StatusCode::NOT_FOUND,
        Json(ErrorResponse { error: "not_found" }),
    )
}

pub fn api_router(state: AppState) -> Router<AppState> {
    let upload_limit = state.config.upload_max_bytes + (1024 * 1024);

    let protected = Router::new()
        .route("/auth/me", get(handler::auth::me))
        .route("/auth/logout", post(handler::auth::logout))
        .route("/dashboard/summary", get(handler::report::dashboard_summary))
        .route("/families", post(handler::family::create_family))
        .route("/families/{id}/persons", post(handler::family::add_person))
        .route(
            "/families/{id}",
            get(handler::family::get_family)
                .put(handler::family::update_family)
                .delete(handler::family::delete_family),
        )
        .route(
            "/persons/{id}",
            get(handler::family::get_person)
                .put(handler::family::update_person)
                .delete(handler::family::delete_person),
        )
        .route(
            "/import/excel",
            post(handler::family::import_excel).layer(DefaultBodyLimit::max(upload_limit)),
        )
        .route(
            "/templates/{filename}",
            get(handler::family::download_template),
        )
        .route("/all-data", get(handler::report::all_data))
        .route("/pus", get(handler::report::pus))
        .route("/ibu-hamil", get(handler::report::ibu_hamil))
        .route("/balita", get(handler::report::balita))
        .route("/remaja", get(handler::report::remaja))
        .route("/lansia", get(handler::report::lansia))
        .route("/kelompok-balita", get(handler::report::kelompok_balita))
        .route("/kelompok-remaja", get(handler::report::kelompok_remaja))
        .route(
            "/kelompok-usia-subur",
            get(handler::report::kelompok_usia_subur),
        )
        .route(
            "/kelompok-usia-lansia",
            get(handler::report::kelompok_usia_lansia),
        )
        .route("/kelompok-kb", get(handler::report::kelompok_kb))
        .route(
            "/keluarga-disabilitas",
            get(handler::report::keluarga_disabilitas),
        )
        .route(
            "/keluarga-putus-sekolah",
            get(handler::report::keluarga_putus_sekolah),
        )
        .route("/export/{report}", get(handler::report::export_report))
        .route_layer(middleware::from_fn_with_state(
            state,
            handler::middleware::require_auth,
        ));

    Router::new()
        .route("/health", get(handler::health::health_check))
        .route("/auth/login", post(handler::auth::login))
        .route(
            "/auth/forgot-password",
            any(handler::auth::password_reset_disabled),
        )
        .route(
            "/auth/reset-password",
            any(handler::auth::password_reset_disabled),
        )
        .merge(protected)
        .fallback(api_not_found)
}
