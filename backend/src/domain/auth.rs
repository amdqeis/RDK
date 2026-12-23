use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Superadmin,
    Admin,
    Rw(u8),
}

impl Role {
    pub fn parse(raw: &str) -> Result<Self, AppError> {
        let trimmed = raw.trim();
        if trimmed.eq_ignore_ascii_case("superadmin") {
            return Ok(Self::Superadmin);
        }
        if trimmed.eq_ignore_ascii_case("admin") {
            return Ok(Self::Admin);
        }
        let rw: u8 = trimmed
            .parse()
            .map_err(|_| AppError::Forbidden(format!("Peran tidak dikenali: '{trimmed}'.")))?;
        if (1..=12).contains(&rw) {
            Ok(Self::Rw(rw))
        } else {
            Err(AppError::Forbidden(format!(
                "Wilayah RW peran tidak valid: '{trimmed}'."
            )))
        }
    }

    pub fn as_str(&self) -> String {
        match self {
            Self::Superadmin => "superadmin".to_string(),
            Self::Admin => "admin".to_string(),
            Self::Rw(rw) => format!("{rw:02}"),
        }
    }

    pub fn is_admin(&self) -> bool {
        matches!(self, Self::Superadmin | Self::Admin)
    }

    pub fn rw_filter(&self) -> Option<String> {
        match self {
            Self::Superadmin | Self::Admin => None,
            Self::Rw(rw) => Some(format!("{rw:02}")),
        }
    }

    pub fn can_access_rw(&self, rw: &str) -> bool {
        match self {
            Self::Superadmin | Self::Admin => true,
            Self::Rw(assigned) => format!("{assigned:02}") == rw.trim(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct UserRecord {
    pub uid: i32,
    pub username: String,
    pub email: Option<String>,
    pub password: String,
    pub role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedSession {
    pub session_id: i64,
    pub user_id: i32,
    pub username: String,
    pub role: String,
    pub csrf_token: String,
    pub remember_me: bool,
    pub expires_at: Option<DateTime<Utc>>,
    pub last_seen_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct AuthSession {
    pub session_id: i64,
    pub user_id: i32,
    pub username: String,
    pub role: Role,
    pub csrf_token: String,
    pub remember_me: bool,
    pub expires_at: Option<DateTime<Utc>>,
    pub last_seen_at: DateTime<Utc>,
    pub raw_token: String,
    pub refresh_cookie: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct UserProfile {
    pub uid: i32,
    pub username: String,
    pub role: String,
    pub csrf_token: String,
    pub remember_me: bool,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub remember_me: bool,
}

#[derive(Debug, Clone)]
pub struct LoginResult {
    pub user: UserProfile,
    pub raw_token: String,
    pub csrf_token: String,
    pub remember_me: bool,
}
