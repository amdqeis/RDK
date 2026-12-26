use std::time::Duration;

use redis::aio::ConnectionManager;
use redis::{AsyncCommands, Client, RedisResult};
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::time::timeout;

const REDIS_TIMEOUT: Duration = Duration::from_millis(200);
const VERSION_TTL_SECS: u64 = 86_400;
const RESERVE_LOGIN_LUA: &str = r#"
local user_count = redis.call('ZCARD', KEYS[1])
local ip_count = redis.call('ZCARD', KEYS[2])
if user_count >= tonumber(ARGV[1]) or ip_count >= tonumber(ARGV[2]) then
    return 0
end
redis.call('ZADD', KEYS[1], 0, ARGV[4])
redis.call('EXPIRE', KEYS[1], ARGV[3])
redis.call('ZADD', KEYS[2], 0, ARGV[4])
redis.call('EXPIRE', KEYS[2], ARGV[3])
return 1
"#;
const RELEASE_LOGIN_LUA: &str = r#"
for index = 1, 2 do
    redis.call('ZREM', KEYS[index], ARGV[1])
    if redis.call('ZCARD', KEYS[index]) == 0 then
        redis.call('DEL', KEYS[index])
    end
end
return 1
"#;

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
                tracing::warn!(error = %err, "Redis unavailable at startup; using bounded in-memory login rate limiting");
                Self { manager: None }
            }
            Err(_) => {
                tracing::warn!("Redis connection timed out at startup; using bounded in-memory login rate limiting");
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

    pub async fn reserve_login_attempt(
        &self,
        username_key: &str,
        ip_key: &str,
        username_limit: u64,
        ip_limit: u64,
        ttl_secs: u64,
        token: &str,
    ) -> Option<bool> {
        let mut conn = self.manager.clone()?;
        let script = redis::Script::new(RESERVE_LOGIN_LUA);
        let mut invocation = script.prepare_invoke();
        invocation
            .key(username_key)
            .key(ip_key)
            .arg(username_limit)
            .arg(ip_limit)
            .arg(ttl_secs)
            .arg(token);
        let result: Result<RedisResult<i64>, _> =
            timeout(REDIS_TIMEOUT, invocation.invoke_async(&mut conn)).await;
        match result {
            Ok(Ok(1)) => Some(true),
            Ok(Ok(_)) => Some(false),
            Ok(Err(err)) => {
                tracing::warn!(error = %err, "Redis login reservation failed");
                None
            }
            Err(_) => {
                tracing::warn!("Redis login reservation timed out");
                None
            }
        }
    }

    pub async fn release_login_attempt(&self, username_key: &str, ip_key: &str, token: &str) {
        let Some(mut conn) = self.manager.clone() else {
            return;
        };
        let script = redis::Script::new(RELEASE_LOGIN_LUA);
        let mut invocation = script.prepare_invoke();
        invocation.key(username_key).key(ip_key).arg(token);
        let result: Result<RedisResult<i64>, _> =
            timeout(REDIS_TIMEOUT, invocation.invoke_async(&mut conn)).await;
        match result {
            Ok(Ok(_)) => {}
            Ok(Err(err)) => tracing::warn!(error = %err, "Redis login reservation release failed"),
            Err(_) => tracing::warn!("Redis login reservation release timed out"),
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
