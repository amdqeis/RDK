use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};

use crate::domain::auth::{CachedSession, UserRecord};
use crate::error::AppError;
use crate::repository::redis::RedisCache;

const SESSION_CACHE_TTL_SECS: i64 = 3600;

#[derive(Clone)]
pub struct AuthRepo {
    pool: PgPool,
    redis: RedisCache,
    mem_limiter: Arc<Mutex<HashMap<String, (u64, Instant)>>>,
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

    pub async fn get_cached_session(&self, token_hash_hex: &str) -> Option<CachedSession> {
        self.redis
            .get_json(&format!("rdk:sess:{token_hash_hex}"))
            .await
    }

    pub async fn cache_session(&self, token_hash_hex: &str, session: &CachedSession) {
        let ttl = if session.remember_me {
            SESSION_CACHE_TTL_SECS as u64
        } else if let Some(expires_at) = session.expires_at {
            let remaining = (expires_at - Utc::now()).num_seconds();
            if remaining <= 0 {
                return;
            }
            remaining.min(SESSION_CACHE_TTL_SECS) as u64
        } else {
            return;
        };

        self.redis
            .set_json_ex(&format!("rdk:sess:{token_hash_hex}"), session, ttl)
            .await;
    }

    pub async fn delete_cached_session(&self, token_hash_hex: &str) {
        self.redis.del(&format!("rdk:sess:{token_hash_hex}")).await;
    }

    pub async fn check_login_rate_limit(
        &self,
        ip: &str,
        username_lower: &str,
    ) -> Result<(), u64> {
        let user_key = format!("rdk:rl:login:{ip}:{username_lower}");
        let ip_key = format!("rdk:rl:login_ip:{ip}");

        let (user_count, ip_count) = match (
            self.redis.get_u64(&user_key).await,
            self.redis.get_u64(&ip_key).await,
        ) {
            (Some(u), Some(i)) => (u, i),
            _ => (self.mem_get(&user_key), self.mem_get(&ip_key)),
        };

        if user_count >= self.rate_limit_max || ip_count >= self.rate_limit_ip_max {
            return Err(self.rate_limit_window_secs);
        }
        Ok(())
    }

    pub async fn record_login_failure(&self, ip: &str, username_lower: &str) {
        let user_key = format!("rdk:rl:login:{ip}:{username_lower}");
        let ip_key = format!("rdk:rl:login_ip:{ip}");

        let user_res = self
            .redis
            .incr_with_ttl(&user_key, self.rate_limit_window_secs)
            .await;
        let ip_res = self
            .redis
            .incr_with_ttl(&ip_key, self.rate_limit_window_secs)
            .await;

        if user_res.is_none() || ip_res.is_none() {
            self.mem_incr(&user_key);
            self.mem_incr(&ip_key);
        }
    }

    pub async fn clear_login_failures(&self, ip: &str, username_lower: &str) {
        let user_key = format!("rdk:rl:login:{ip}:{username_lower}");
        self.redis.del(&user_key).await;
        if let Ok(mut map) = self.mem_limiter.lock() {
            map.remove(&user_key);
        }
    }

    fn mem_get(&self, key: &str) -> u64 {
        let Ok(mut map) = self.mem_limiter.lock() else {
            return 0;
        };
        let now = Instant::now();
        map.retain(|_, (_, exp)| *exp > now);
        map.get(key).map(|(c, _)| *c).unwrap_or(0)
    }

    fn mem_incr(&self, key: &str) {
        let Ok(mut map) = self.mem_limiter.lock() else {
            return;
        };
        let now = Instant::now();
        map.retain(|_, (_, exp)| *exp > now);
        let expiry = now + Duration::from_secs(self.rate_limit_window_secs);
        let entry = map.entry(key.to_string()).or_insert((0, expiry));
        entry.0 += 1;
        entry.1 = expiry;
    }
}
