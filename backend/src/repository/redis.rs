use std::time::Duration;

use redis::aio::ConnectionManager;
use redis::{AsyncCommands, Client, RedisResult};
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::time::timeout;

const REDIS_TIMEOUT: Duration = Duration::from_millis(200);
const VERSION_TTL_SECS: u64 = 86_400;

#[derive(Clone)]
pub struct RedisCache {
    manager: Option<ConnectionManager>,
}

impl RedisCache {
    pub async fn connect(url: Option<&str>) -> Self {
        let Some(url) = url else {
            return Self { manager: None };
        };

        let client = match Client::open(url) {
            Ok(client) => client,
            Err(err) => {
                tracing::warn!(error = %err, "invalid Redis URL, running in Postgres-only mode");
                return Self { manager: None };
            }
        };

        match timeout(REDIS_TIMEOUT, ConnectionManager::new(client)).await {
            Ok(Ok(manager)) => {
                tracing::info!("connected to Redis cache");
                Self {
                    manager: Some(manager),
                }
            }
            Ok(Err(err)) => {
                tracing::warn!(error = %err, "Redis unavailable at startup, running fail-open");
                Self { manager: None }
            }
            Err(_) => {
                tracing::warn!("Redis connection timed out at startup, running fail-open");
                Self { manager: None }
            }
        }
    }

    pub fn disabled() -> Self {
        Self { manager: None }
    }

    pub async fn ping(&self) -> bool {
        let Some(mut conn) = self.manager.clone() else {
            return false;
        };
        matches!(
            timeout(REDIS_TIMEOUT, redis::cmd("PING").query_async::<String>(&mut conn)).await,
            Ok(Ok(pong)) if pong == "PONG"
        )
    }

    pub async fn get_json<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let mut conn = self.manager.clone()?;
        let result: Result<RedisResult<Option<String>>, _> =
            timeout(REDIS_TIMEOUT, conn.get(key)).await;
        match result {
            Ok(Ok(Some(raw))) => serde_json::from_str(&raw).ok(),
            Ok(Ok(None)) => None,
            Ok(Err(err)) => {
                tracing::warn!(key, error = %err, "Redis GET failed");
                None
            }
            Err(_) => {
                tracing::warn!(key, "Redis GET timed out");
                None
            }
        }
    }

    pub async fn set_json_ex<T: Serialize>(&self, key: &str, value: &T, ttl_secs: u64) {
        let Some(mut conn) = self.manager.clone() else {
            return;
        };
        if ttl_secs == 0 {
            return;
        }
        let Ok(payload) = serde_json::to_string(value) else {
            return;
        };
        let result: Result<RedisResult<()>, _> =
            timeout(REDIS_TIMEOUT, conn.set_ex(key, payload, ttl_secs)).await;
        match result {
            Ok(Ok(())) => {}
            Ok(Err(err)) => tracing::warn!(key, error = %err, "Redis SETEX failed"),
            Err(_) => tracing::warn!(key, "Redis SETEX timed out"),
        }
    }

    pub async fn del(&self, key: &str) {
        let Some(mut conn) = self.manager.clone() else {
            return;
        };
        let result: Result<RedisResult<()>, _> = timeout(REDIS_TIMEOUT, conn.del(key)).await;
        match result {
            Ok(Ok(())) => {}
            Ok(Err(err)) => tracing::warn!(key, error = %err, "Redis DEL failed"),
            Err(_) => tracing::warn!(key, "Redis DEL timed out"),
        }
    }

    pub async fn get_u64(&self, key: &str) -> Option<u64> {
        let mut conn = self.manager.clone()?;
        let result: Result<RedisResult<Option<u64>>, _> =
            timeout(REDIS_TIMEOUT, conn.get(key)).await;
        match result {
            Ok(Ok(val)) => Some(val.unwrap_or(0)),
            Ok(Err(err)) => {
                tracing::warn!(key, error = %err, "Redis GET u64 failed");
                None
            }
            Err(_) => {
                tracing::warn!(key, "Redis GET u64 timed out");
                None
            }
        }
    }

    pub async fn incr_with_ttl(&self, key: &str, ttl_secs: u64) -> Option<u64> {
        let mut conn = self.manager.clone()?;
        let mut pipe = redis::pipe();
        pipe.incr(key, 1u64).expire(key, ttl_secs as i64);
        let result: Result<RedisResult<(u64, bool)>, _> =
            timeout(REDIS_TIMEOUT, pipe.query_async(&mut conn)).await;
        match result {
            Ok(Ok((count, _))) => Some(count),
            Ok(Err(err)) => {
                tracing::warn!(key, error = %err, "Redis INCR failed");
                None
            }
            Err(_) => {
                tracing::warn!(key, "Redis INCR timed out");
                None
            }
        }
    }

    pub async fn invalidate_rw_cache(&self, rw: &str) {
        let Some(mut conn) = self.manager.clone() else {
            return;
        };
        let rw_key = format!("rdk:ver:rw:{rw}");
        let all_key = "rdk:ver:all";
        let mut pipe = redis::pipe();
        pipe.incr(&rw_key, 1u64)
            .expire(&rw_key, VERSION_TTL_SECS as i64)
            .incr(all_key, 1u64)
            .expire(all_key, VERSION_TTL_SECS as i64);
        let result: Result<RedisResult<()>, _> =
            timeout(REDIS_TIMEOUT, pipe.query_async(&mut conn)).await;
        match result {
            Ok(Ok(())) => {}
            Ok(Err(err)) => tracing::warn!(rw, error = %err, "Redis cache invalidation failed"),
            Err(_) => tracing::warn!(rw, "Redis cache invalidation timed out"),
        }
    }
}
