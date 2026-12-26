use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};

use crate::domain::auth::{CachedSession, UserRecord};
use crate::error::AppError;
use crate::repository::redis::RedisCache;

const MAX_FALLBACK_RATE_KEYS: usize = 20_000;
type LoginReservationMap = HashMap<String, (HashSet<String>, Instant)>;
type SharedLoginReservationMap = Arc<Mutex<LoginReservationMap>>;

#[derive(Clone)]
pub struct LoginAttemptReservation {
    redis_confirmed: bool,
    token: String,
}

#[derive(Clone)]
pub struct AuthRepo {
    pool: PgPool,
    redis: RedisCache,
    mem_limiter: SharedLoginReservationMap,
    rate_limit_max: u64,
    rate_limit_ip_max: u64,
    rate_limit_window_secs: u64,
}

impl AuthRepo {
    pub fn new(
        pool: PgPool,
        redis: RedisCache,
        rate_limit_max: u64,
        rate_limit_ip_max: u64,
        rate_limit_window_secs: u64,
    ) -> Self {
        Self {
            pool,
            redis,
            mem_limiter: Arc::new(Mutex::new(HashMap::new())),
            rate_limit_max,
            rate_limit_ip_max,
            rate_limit_window_secs,
        }
    }

    pub async fn find_user_by_username(
        &self,
        username: &str,
    ) -> Result<Option<UserRecord>, AppError> {
        let row = sqlx::query(
            r#"
            SELECT uid, username, email, password, role
            FROM "user"
            WHERE username = $1
            "#,
        )
        .bind(username)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| UserRecord {
            uid: r.get("uid"),
            username: r.get("username"),
            email: r.get("email"),
            password: r.get("password"),
            role: r.get("role"),
        }))
    }

    pub async fn update_user_password(&self, uid: i32, password_hash: &str) -> Result<(), AppError> {
        sqlx::query(
            r#"
            UPDATE "user"
            SET password = $2
            WHERE uid = $1
            "#,
        )
        .bind(uid)
        .bind(password_hash)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn insert_session(
        &self,
        user_id: i32,
        token_hash: &[u8],
        csrf_token: &str,
        remember_me: bool,
        expires_at: Option<DateTime<Utc>>,
        user_agent: Option<&str>,
        ip_address: Option<&str>,
    ) -> Result<(i64, DateTime<Utc>), AppError> {
        let row = sqlx::query(
            r#"
            INSERT INTO user_sessions (
                user_id, token_hash, csrf_token, remember_me, expires_at, user_agent, ip_address
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            RETURNING id, last_seen_at
            "#,
        )
        .bind(user_id)
        .bind(token_hash)
        .bind(csrf_token)
        .bind(remember_me)
        .bind(expires_at)
        .bind(user_agent)
        .bind(ip_address)
        .fetch_one(&self.pool)
        .await?;

        Ok((row.get("id"), row.get("last_seen_at")))
    }

    pub async fn find_active_session_by_hash(
        &self,
        token_hash: &[u8],
    ) -> Result<Option<CachedSession>, AppError> {
        let row = sqlx::query(
            r#"
            SELECT
                s.id,
                s.user_id,
                u.username,
                u.role,
                s.csrf_token,
                s.remember_me,
                s.expires_at,
                s.last_seen_at
            FROM user_sessions s
            JOIN "user" u ON u.uid = s.user_id
            WHERE s.token_hash = $1
              AND s.revoked_at IS NULL
            "#,
        )
        .bind(token_hash)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| {
            let csrf: String = r.get("csrf_token");
            CachedSession {
                session_id: r.get("id"),
                user_id: r.get("user_id"),
                username: r.get("username"),
                role: r.get("role"),
                csrf_token: csrf.trim().to_string(),
                remember_me: r.get("remember_me"),
                expires_at: r.get("expires_at"),
                last_seen_at: r.get("last_seen_at"),
            }
        }))
    }

    pub async fn touch_session_last_seen(
        &self,
        session_id: i64,
        now: DateTime<Utc>,
    ) -> Result<(), AppError> {
        sqlx::query(
            r#"
            UPDATE user_sessions
            SET last_seen_at = $2
            WHERE id = $1 AND revoked_at IS NULL
            "#,
        )
        .bind(session_id)
        .bind(now)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn revoke_session_by_hash(&self, token_hash: &[u8]) -> Result<bool, AppError> {
        let result = sqlx::query(
            r#"
            UPDATE user_sessions
            SET revoked_at = NOW()
            WHERE token_hash = $1 AND revoked_at IS NULL
            "#,
        )
        .bind(token_hash)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() > 0)
    }

    pub async fn reserve_login_attempt(
        &self,
        ip: &str,
        username_lower: &str,
        token: &str,
    ) -> Result<LoginAttemptReservation, u64> {
        let user_key = format!("rdk:rl:v2:login:{ip}:{username_lower}");
        let ip_key = format!("rdk:rl:v2:login_ip:{ip}");
        if !self.mem_reserve(&user_key, &ip_key, token) {
            return Err(self.rate_limit_window_secs);
        }

        match self
            .redis
            .reserve_login_attempt(
                &user_key,
                &ip_key,
                self.rate_limit_max,
                self.rate_limit_ip_max,
                self.rate_limit_window_secs,
                token,
            )
            .await
        {
            Some(true) => Ok(LoginAttemptReservation {
                redis_confirmed: true,
                token: token.to_string(),
            }),
            Some(false) => {
                self.mem_release(&user_key, &ip_key, token);
                Err(self.rate_limit_window_secs)
            }
            None => Ok(LoginAttemptReservation {
                redis_confirmed: false,
                token: token.to_string(),
            }),
        }
    }

    pub async fn release_login_attempt(
        &self,
        ip: &str,
        username_lower: &str,
        reservation: LoginAttemptReservation,
    ) {
        let user_key = format!("rdk:rl:v2:login:{ip}:{username_lower}");
        let ip_key = format!("rdk:rl:v2:login_ip:{ip}");
        self.mem_release(&user_key, &ip_key, &reservation.token);
        if reservation.redis_confirmed {
            self.redis
                .release_login_attempt(&user_key, &ip_key, &reservation.token)
                .await;
        }
    }

    fn mem_reserve(&self, user_key: &str, ip_key: &str, token: &str) -> bool {
        let Ok(mut map) = self.mem_limiter.lock() else {
            return false;
        };
        let now = Instant::now();
        map.retain(|_, (_, exp)| *exp > now);
        let user_count = map.get(user_key).map(|(tokens, _)| tokens.len() as u64).unwrap_or(0);
        let ip_count = map.get(ip_key).map(|(tokens, _)| tokens.len() as u64).unwrap_or(0);
        if user_count >= self.rate_limit_max || ip_count >= self.rate_limit_ip_max {
            return false;
        }
        let new_keys = usize::from(!map.contains_key(user_key))
            + usize::from(!map.contains_key(ip_key));
        if map.len().saturating_add(new_keys) > MAX_FALLBACK_RATE_KEYS {
            return false;
        }
        let expires = now + Duration::from_secs(self.rate_limit_window_secs);
        for key in [user_key, ip_key] {
            let entry = map
                .entry(key.to_string())
                .or_insert_with(|| (HashSet::new(), expires));
            entry.0.insert(token.to_string());
            entry.1 = expires;
        }
        true
    }

    fn mem_release(&self, user_key: &str, ip_key: &str, token: &str) {
        let Ok(mut map) = self.mem_limiter.lock() else {
            return;
        };
        for key in [user_key, ip_key] {
            if let Some((tokens, _)) = map.get_mut(key) {
                tokens.remove(token);
                if tokens.is_empty() {
                    map.remove(key);
                }
            }
        }
    }
}
