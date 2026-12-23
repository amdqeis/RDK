use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use crate::state::AppState;

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    service: &'static str,
    database: &'static str,
    redis: &'static str,
}

pub async fn health_check(State(state): State<AppState>) -> Response {
    let (db_ok, redis_ok) = state.health_service.check().await;

    let status = if db_ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };

    (
        status,
        Json(HealthResponse {
            status: if db_ok { "ok" } else { "error" },
            service: "rdk-backend",
            database: if db_ok { "up" } else { "down" },
            redis: if redis_ok { "up" } else { "degraded" },
        }),
    )
        .into_response()
}
