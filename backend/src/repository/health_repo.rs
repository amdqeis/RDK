use sqlx::PgPool;

use crate::repository::redis::RedisCache;

#[derive(Clone)]
pub struct HealthRepo {
    pool: PgPool,
    redis: RedisCache,
}

impl HealthRepo {
    pub fn new(pool: PgPool, redis: RedisCache) -> Self {
        Self { pool, redis }
    }

    pub async fn check(&self) -> (bool, bool) {
        let db_ok = sqlx::query_scalar::<_, i32>("SELECT 1")
            .fetch_one(&self.pool)
            .await
            .is_ok();
        let redis_ok = self.redis.ping().await;
        (db_ok, redis_ok)
    }
}
