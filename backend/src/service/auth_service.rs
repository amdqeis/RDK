use std::sync::OnceLock;

use argon2::password_hash::rand_core::OsRng as ArgonOsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use chrono::{Duration, Utc};
use rand::TryRngCore;
use rand::rngs::OsRng;
use sha2::{Digest, Sha256};

use crate::domain::auth::{AuthSession, LoginRequest, LoginResult, Role, UserProfile};
use crate::error::AppError;
use crate::repository::auth_repo::AuthRepo;

const REMEMBER_ME_REFRESH_SECS: i64 = 3600;
static DUMMY_ARGON2_HASH: OnceLock<String> = OnceLock::new();

#[derive(Clone)]
pub struct AuthService {
    repo: AuthRepo,
}

impl AuthService {
    pub fn new(repo: AuthRepo) -> Self {
        Self { repo }
    }

    pub async fn login(
        &self,
        req: LoginRequest,
        ip: &str,
        user_agent: Option<&str>,
    ) -> Result<LoginResult, AppError> {
        let username = req.username.trim().to_string();
        if username.is_empty() || req.password.is_empty() {
            return Err(AppError::BadRequest(
                "Nama pengguna dan kata sandi wajib diisi.".to_string(),
            ));
        }
        if username.chars().count() > 80 {
            return Err(AppError::BadRequest(
                "Nama pengguna maksimal 80 karakter.".to_string(),
            ));
        }

        let username_lower = username.to_ascii_lowercase();
        let reservation_token = hex::encode(generate_random_bytes());
        let reservation = self
            .repo
            .reserve_login_attempt(ip, &username_lower, &reservation_token)
            .await
            .map_err(|retry_after_secs| AppError::TooManyRequests {
                message: "Terlalu banyak percobaan login. Silakan coba lagi nanti.".to_string(),
                retry_after_secs,
            })?;

        let user = self.repo.find_user_by_username(&username).await?;
        let Some(user) = user else {
            let dummy_pw = req.password;
            let _ = tokio::task::spawn_blocking(move || verify_dummy_password(&dummy_pw)).await;
            return Err(AppError::Unauthorized(
                "Nama pengguna atau kata sandi tidak valid.".to_string(),
            ));
        };

        let (valid, needs_rehash) = verify_password(req.password.clone(), user.password.clone()).await?;
        if !valid {
            return Err(AppError::Unauthorized(
                "Nama pengguna atau kata sandi tidak valid.".to_string(),
            ));
        }

        let role = Role::parse(&user.role)?;
        self.repo
            .release_login_attempt(ip, &username_lower, reservation)
            .await;

        if needs_rehash {
            let new_hash = hash_password(req.password).await?;
            self.repo.update_user_password(user.uid, &new_hash).await?;
        }

        let raw_bytes = generate_random_bytes();
        let raw_token = hex::encode(raw_bytes);
        let token_hash = Sha256::digest(raw_bytes);

        let csrf_token = hex::encode(generate_random_bytes());
        let expires_at = if req.remember_me {
            None
        } else {
            Some(Utc::now() + Duration::hours(24))
        };

        let _session = self
            .repo
            .insert_session(
                user.uid,
                token_hash.as_slice(),
                &csrf_token,
                req.remember_me,
                expires_at,
                user_agent,
                Some(ip),
            )
            .await?;

        let profile = UserProfile {
            uid: user.uid,
            username: user.username,
            role: role.as_str(),
            csrf_token: csrf_token.clone(),
            remember_me: req.remember_me,
            expires_at,
        };

        Ok(LoginResult {
            user: profile,
            raw_token,
            csrf_token,
            remember_me: req.remember_me,
        })
    }

    pub async fn authenticate(&self, raw_token: &str) -> Result<AuthSession, AppError> {
        let (token_hash, _) = hash_raw_token(raw_token)
            .ok_or_else(|| AppError::Unauthorized("Sesi tidak valid.".to_string()))?;

        // PostgreSQL is authoritative for revocation and role changes. Reading each
        // request avoids stale cached roles and cache refill racing with logout.
        let cached = self
            .repo
            .find_active_session_by_hash(token_hash.as_slice())
            .await?
            .ok_or_else(|| AppError::Unauthorized("Sesi tidak valid.".to_string()))?;

        let now = Utc::now();
        if !cached.remember_me
            && let Some(expires_at) = cached.expires_at
            && expires_at <= now
        {
            return Err(AppError::Unauthorized(
                "Sesi telah berakhir. Silakan masuk kembali.".to_string(),
            ));
        }

        let role = Role::parse(&cached.role)?;
        let last_seen_at = cached.last_seen_at;
        let refresh_cookie = cached.remember_me
            && (now - last_seen_at).num_seconds() >= REMEMBER_ME_REFRESH_SECS;
        if refresh_cookie {
            self.repo.touch_session_last_seen(cached.session_id, now).await?;
        }

        Ok(AuthSession {
            session_id: cached.session_id,
            user_id: cached.user_id,
            username: cached.username,
            role,
            csrf_token: cached.csrf_token,
            remember_me: cached.remember_me,
            expires_at: cached.expires_at,
            last_seen_at,
            raw_token: raw_token.to_string(),
            refresh_cookie,
        })
    }

    pub async fn logout(&self, raw_token: &str) -> Result<(), AppError> {
        let Some((token_hash, _)) = hash_raw_token(raw_token) else {
            return Ok(());
        };
        let _ = self
            .repo
            .revoke_session_by_hash(token_hash.as_slice())
            .await?;
        Ok(())
    }
}

pub async fn hash_password(password: String) -> Result<String, AppError> {
    tokio::task::spawn_blocking(move || hash_password_sync(&password))
        .await
        .map_err(|err| AppError::Internal(err.to_string()))?
}

fn hash_password_sync(password: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut ArgonOsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|err| AppError::Internal(format!("password hashing failed: {err}")))
}

async fn verify_password(password: String, stored_hash: String) -> Result<(bool, bool), AppError> {
    tokio::task::spawn_blocking(move || {
        if stored_hash.starts_with("$argon2") {
            let parsed = match PasswordHash::new(&stored_hash) {
                Ok(parsed) => parsed,
                Err(_) => return Ok((false, false)),
            };
            let ok = Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok();
            Ok((ok, false))
        } else if stored_hash.starts_with("$2a$")
            || stored_hash.starts_with("$2b$")
            || stored_hash.starts_with("$2y$")
        {
            let ok = bcrypt::verify(&password, &stored_hash).unwrap_or(false);
            Ok((ok, ok))
        } else {
            Ok((false, false))
        }
    })
    .await
    .map_err(|err| AppError::Internal(err.to_string()))?
}

fn verify_dummy_password(password: &str) {
    let dummy = DUMMY_ARGON2_HASH
        .get_or_init(|| hash_password_sync("rdk-dummy-constant-value").unwrap_or_default());
    if let Ok(parsed) = PasswordHash::new(dummy) {
        let _ = Argon2::default().verify_password(password.as_bytes(), &parsed);
    }
}

fn generate_random_bytes() -> [u8; 32] {
    let mut bytes = [0u8; 32];
    OsRng
        .try_fill_bytes(&mut bytes)
        .expect("OS CSPRNG unavailable");
    bytes
}

pub fn hash_raw_token(raw_token: &str) -> Option<([u8; 32], String)> {
    if raw_token.len() != 64 {
        return None;
    }
    let decoded = hex::decode(raw_token).ok()?;
    if decoded.len() != 32 {
        return None;
    }
    let digest = Sha256::digest(&decoded);
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    let hex_str = hex::encode(out);
    Some((out, hex_str))
}
