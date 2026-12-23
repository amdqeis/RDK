use axum::Json;
use axum::http::header::RETRY_AFTER;
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("{0}")]
    BadRequest(String),
    #[error("{0}")]
    Unauthorized(String),
    #[error("{0}")]
    Forbidden(String),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{0}")]
    Gone(String),
    #[error("{message}")]
    TooManyRequests {
        message: String,
        retry_after_secs: u64,
    },
    #[error("{0}")]
    Internal(String),
}

#[derive(Serialize)]
struct ErrorBody<'a> {
    error: &'a str,
    message: &'a str,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code, message, retry_after) = match &self {
            Self::BadRequest(msg) => (StatusCode::BAD_REQUEST, "bad_request", msg.as_str(), None),
            Self::Unauthorized(msg) => (StatusCode::UNAUTHORIZED, "unauthorized", msg.as_str(), None),
            Self::Forbidden(msg) => (StatusCode::FORBIDDEN, "forbidden", msg.as_str(), None),
            Self::NotFound(msg) => (StatusCode::NOT_FOUND, "not_found", msg.as_str(), None),
            Self::Conflict(msg) => (StatusCode::CONFLICT, "conflict", msg.as_str(), None),
            Self::Gone(msg) => (
                StatusCode::GONE,
                "password_reset_disabled",
                msg.as_str(),
                None,
            ),
            Self::TooManyRequests {
                message,
                retry_after_secs,
            } => (
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limited",
                message.as_str(),
                Some(*retry_after_secs),
            ),
            Self::Internal(msg) => {
                tracing::error!(error = %msg, "internal server error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    "Terjadi kesalahan pada server.",
                    None,
                )
            }
        };

        let mut response = (
            status,
            Json(ErrorBody {
                error: code,
                message,
            }),
        )
            .into_response();

        if let Some(secs) = retry_after
            && let Ok(val) = HeaderValue::from_str(&secs.to_string())
        {
            response.headers_mut().insert(RETRY_AFTER, val);
        }

        response
    }
}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        match err {
            sqlx::Error::RowNotFound => Self::NotFound("Data tidak ditemukan.".to_string()),
            sqlx::Error::Database(db_err) => {
                let code = db_err.code().as_deref().unwrap_or_default().to_string();
                let constraint = db_err.constraint().unwrap_or_default().to_string();
                match code.as_str() {
                    "23505" => {
                        if constraint.contains("kk") {
                            Self::Conflict("Nomor KK sudah terdaftar.".to_string())
                        } else if constraint.contains("nik") {
                            Self::Conflict("NIK sudah terdaftar.".to_string())
                        } else if constraint.contains("username") {
                            Self::Conflict("Nama pengguna sudah terdaftar.".to_string())
                        } else {
                            Self::Conflict("Data duplikat sudah terdaftar.".to_string())
                        }
                    }
                    "23503" | "23514" => {
                        Self::BadRequest("Data tidak memenuhi aturan integritas.".to_string())
                    }
                    _ => Self::Internal(db_err.to_string()),
                }
            }
            other => Self::Internal(other.to_string()),
        }
    }
}
