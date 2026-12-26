use axum::extract::{OriginalUri, Request, State};
use axum::http::header::{HOST, ORIGIN, SET_COOKIE};
use axum::http::{HeaderValue, Method};
use axum::middleware::Next;
use axum::response::Response;
use axum_extra::extract::cookie::CookieJar;
use subtle::ConstantTimeEq;

use crate::config::AppConfig;
use crate::domain::auth::AuthSession;
use crate::error::AppError;
use crate::state::AppState;

pub const SESSION_COOKIE_NAME: &str = "rdk_session";
pub const CSRF_COOKIE_NAME: &str = "rdk_csrf";
pub const CSRF_HEADER_NAME: &str = "x-csrf-token";
pub const REMEMBER_ME_MAX_AGE_SECS: i64 = 34_560_000;
pub const STANDARD_MAX_AGE_SECS: i64 = 86_400;

pub fn build_cookie_headers(
    config: &AppConfig,
    raw_token: &str,
    csrf_token: &str,
    remember_me: bool,
) -> [HeaderValue; 2] {
    let max_age = if remember_me {
        REMEMBER_ME_MAX_AGE_SECS
    } else {
        STANDARD_MAX_AGE_SECS
    };
    let same_site = normalize_same_site(&config.cookie_same_site);
    let secure_attr = if config.cookie_secure { "; Secure" } else { "" };

    let session_cookie = format!(
        "{SESSION_COOKIE_NAME}={raw_token}; Path=/; HttpOnly; SameSite={same_site}; Max-Age={max_age}{secure_attr}"
    );
    let csrf_cookie = format!(
        "{CSRF_COOKIE_NAME}={csrf_token}; Path=/; SameSite={same_site}; Max-Age={max_age}{secure_attr}"
    );

    [
        HeaderValue::from_str(&session_cookie).expect("valid session cookie header"),
        HeaderValue::from_str(&csrf_cookie).expect("valid csrf cookie header"),
    ]
}

pub fn build_clear_cookie_headers(config: &AppConfig) -> [HeaderValue; 2] {
    let same_site = normalize_same_site(&config.cookie_same_site);
    let secure_attr = if config.cookie_secure { "; Secure" } else { "" };

    let session_cookie = format!(
        "{SESSION_COOKIE_NAME}=; Path=/; HttpOnly; SameSite={same_site}; Max-Age=0{secure_attr}"
    );
    let csrf_cookie =
        format!("{CSRF_COOKIE_NAME}=; Path=/; SameSite={same_site}; Max-Age=0{secure_attr}");

    [
        HeaderValue::from_str(&session_cookie).expect("valid clear session cookie header"),
        HeaderValue::from_str(&csrf_cookie).expect("valid clear csrf cookie header"),
    ]
}

fn normalize_same_site(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "strict" => "Strict",
        "none" => "None",
        _ => "Lax",
    }
}

pub async fn require_auth(
    State(state): State<AppState>,
    jar: CookieJar,
    mut req: Request,
    next: Next,
) -> Result<Response, AppError> {
    let original_uri = req
        .extensions()
        .get::<OriginalUri>()
        .map(|uri| uri.0.path())
        .unwrap_or_else(|| req.uri().path());
    let raw_token = jar
        .get(SESSION_COOKIE_NAME)
        .map(|cookie| cookie.value().to_string())
        .ok_or_else(|| AppError::Unauthorized("Silakan masuk terlebih dahulu.".to_string()))?;

    let session = state.auth_service.authenticate(&raw_token).await?;

    if is_mutating_method(req.method()) {
        verify_origin(&req, &state.config)?;
        verify_csrf(&req, &jar, &session)?;
    }

    let is_logout = req.method() == Method::POST && original_uri == "/api/auth/logout";
    let refresh_info = if session.refresh_cookie && !is_logout {
        Some((
            session.raw_token.clone(),
            session.csrf_token.clone(),
            session.remember_me,
        ))
    } else {
        None
    };

    req.extensions_mut().insert(session);
    let mut response = next.run(req).await;

    if let Some((token, csrf, remember_me)) = refresh_info {
        for header in build_cookie_headers(&state.config, &token, &csrf, remember_me) {
            response.headers_mut().append(SET_COOKIE, header);
        }
    }

    Ok(response)
}

fn is_mutating_method(method: &Method) -> bool {
    matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    )
}

fn verify_origin(req: &Request, config: &AppConfig) -> Result<(), AppError> {
    let Some(origin) = req.headers().get(ORIGIN).and_then(|v| v.to_str().ok()) else {
        return Ok(());
    };

    if let Some(allowed) = config.cors_origin.as_deref()
        && origin.eq_ignore_ascii_case(allowed.trim_end_matches('/'))
    {
        return Ok(());
    }

    if let Some(host) = req.headers().get(HOST).and_then(|v| v.to_str().ok()) {
        let http_origin = format!("http://{host}");
        let https_origin = format!("https://{host}");
        if origin.eq_ignore_ascii_case(&http_origin) || origin.eq_ignore_ascii_case(&https_origin) {
            return Ok(());
        }
    }

    Err(AppError::Forbidden("Asal permintaan tidak diizinkan.".to_string()))
}

fn verify_csrf(req: &Request, jar: &CookieJar, session: &AuthSession) -> Result<(), AppError> {
    let header_token = req
        .headers()
        .get(CSRF_HEADER_NAME)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .ok_or_else(|| AppError::Forbidden("Token CSRF tidak ditemukan.".to_string()))?;

    let expected = session.csrf_token.as_bytes();
    let header_bytes = header_token.as_bytes();
    if header_bytes.len() != expected.len() || header_bytes.ct_eq(expected).unwrap_u8() != 1 {
        return Err(AppError::Forbidden("Token CSRF tidak valid.".to_string()));
    }

    if let Some(cookie_token) = jar.get(CSRF_COOKIE_NAME).map(|c| c.value()) {
        let cookie_bytes = cookie_token.as_bytes();
        if cookie_bytes.len() != expected.len() || cookie_bytes.ct_eq(expected).unwrap_u8() != 1 {
            return Err(AppError::Forbidden("Token CSRF cookie tidak cocok.".to_string()));
        }
    }

    Ok(())
}
