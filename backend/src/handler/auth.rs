use axum::Json;
use axum::extract::{Extension, State};
use axum::http::header::{SET_COOKIE, USER_AGENT};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};

use crate::domain::auth::{AuthSession, LoginRequest, UserProfile};
use crate::error::AppError;
use crate::handler::middleware::{build_clear_cookie_headers, build_cookie_headers};
use crate::state::AppState;

pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<LoginRequest>,
) -> Result<Response, AppError> {
    let ip = extract_client_ip(&headers);
    let user_agent = headers
        .get(USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);

    let result = state
        .auth_service
        .login(payload, &ip, user_agent.as_deref())
        .await?;

    let mut response = (StatusCode::OK, Json(result.user)).into_response();
    for header in build_cookie_headers(
        &state.config,
        &result.raw_token,
        &result.csrf_token,
        result.remember_me,
    ) {
        response.headers_mut().append(SET_COOKIE, header);
    }

    Ok(response)
}

pub async fn logout(
    State(state): State<AppState>,
    Extension(session): Extension<AuthSession>,
) -> Result<Response, AppError> {
    state.auth_service.logout(&session.raw_token).await?;

    let mut response = StatusCode::NO_CONTENT.into_response();
    for header in build_clear_cookie_headers(&state.config) {
        response.headers_mut().append(SET_COOKIE, header);
    }
    Ok(response)
}

pub async fn me(Extension(session): Extension<AuthSession>) -> Json<UserProfile> {
    Json(UserProfile {
        uid: session.user_id,
        username: session.username,
        role: session.role.as_str(),
        csrf_token: session.csrf_token,
        remember_me: session.remember_me,
        expires_at: session.expires_at,
    })
}

pub async fn password_reset_disabled() -> AppError {
    AppError::Gone("Fitur reset kata sandi dinonaktifkan sementara.".to_string())
}

fn extract_client_ip(headers: &HeaderMap) -> String {
    if let Some(forwarded) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok())
        && let Some(first) = forwarded.split(',').next().map(str::trim)
        && !first.is_empty()
    {
        return first.to_string();
    }
    if let Some(real_ip) = headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
        let trimmed = real_ip.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    "unknown".to_string()
}
