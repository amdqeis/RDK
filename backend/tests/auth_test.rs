use std::net::{IpAddr, SocketAddr};

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::header::{COOKIE, ORIGIN, RETRY_AFTER, SET_COOKIE};
use axum::http::{Request, StatusCode};
use chrono::{Duration, Utc};
use http_body_util::BodyExt;
use rdk_backend::config::AppConfig;
use rdk_backend::repository::redis::RedisCache;
use rdk_backend::service::auth_service::hash_password;
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use tokio::sync::OnceCell;
use tower::ServiceExt;

static INIT_DB: OnceCell<()> = OnceCell::const_new();

fn test_db_url() -> String {
    std::env::var("TEST_DATABASE_URL")
        .unwrap_or_else(|_| "postgresql://key@127.0.0.1:5432/rdk_test".to_string())
}

fn test_redis_url() -> String {
    std::env::var("TEST_REDIS_URL")
        .unwrap_or_else(|_| "redis://127.0.0.1:6379".to_string())
}

fn peer_addr(ip: &str) -> ConnectInfo<SocketAddr> {
    ConnectInfo(SocketAddr::new(ip.parse::<IpAddr>().unwrap(), 12345))
}

async fn setup_app(cookie_secure: bool, redis_url: Option<&str>, rl_max: u64) -> (axum::Router, PgPool, RedisCache) {
    let config = AppConfig {
        database_url: test_db_url(),
        redis_url: redis_url.map(str::to_string),
        cookie_secure,
        login_rate_limit_max: rl_max,
        login_rate_limit_ip_max: rl_max * 3,
        login_rate_limit_window_secs: 60,
        cors_origin: Some("http://localhost:5173".to_string()),
        ..AppConfig::default()
    };

    let pool = rdk_backend::build_pool(&config).await.expect("connect test pg");
    INIT_DB
        .get_or_init(|| async {
            rdk_backend::run_migrations(&pool).await.expect("run migrations");
        })
        .await;

    let redis = RedisCache::connect(config.redis_url.as_deref()).await;
    let state = rdk_backend::build_state(config, pool.clone(), redis.clone());
    (rdk_backend::build_router(state), pool, redis)
}

async fn seed_user(pool: &PgPool, username: &str, password_hash: &str, role: &str) -> i32 {
    sqlx::query(r#"DELETE FROM "user" WHERE username = $1"#)
        .bind(username)
        .execute(pool)
        .await
        .expect("cleanup user");

    let row = sqlx::query(
        r#"
        INSERT INTO "user" (username, password, role)
        VALUES ($1, $2, $3)
        RETURNING uid
        "#,
    )
    .bind(username)
    .bind(password_hash)
    .bind(role)
    .fetch_one(pool)
    .await
    .expect("insert user");
    row.get("uid")
}

fn extract_cookies(headers: &axum::http::HeaderMap) -> (Vec<String>, Option<String>, Option<String>) {
    let raw: Vec<String> = headers
        .get_all(SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_string))
        .collect();
    let mut sess = None;
    let mut csrf = None;
    for cookie in &raw {
        let pair = cookie.split(';').next().unwrap_or_default();
        if let Some(v) = pair.strip_prefix("rdk_session=") {
            sess = Some(v.to_string());
        } else if let Some(v) = pair.strip_prefix("rdk_csrf=") {
            csrf = Some(v.to_string());
        }
    }
    (raw, sess, csrf)
}

async fn read_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

#[tokio::test]
async fn remember_me_session_is_permanent_and_slides_cookie() {
    let redis_url = test_redis_url();
    let (app, pool, redis) = setup_app(true, Some(&redis_url), 10).await;
    let pw_hash = hash_password("secret123".to_string()).await.unwrap();
    let uid = seed_user(&pool, "auth_remember_user", &pw_hash, "01").await;

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header("content-type", "application/json")
                .extension(peer_addr("10.0.0.1"))
                .body(Body::from(
                    json!({
                        "username": "auth_remember_user",
                        "password": "secret123",
                        "remember_me": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::OK);
    let (raw_cookies, session_token, csrf_token) = extract_cookies(resp.headers());
    let session_token = session_token.unwrap();
    let csrf_token = csrf_token.unwrap();
    let session_cookie_hdr = raw_cookies
        .iter()
        .find(|c| c.starts_with("rdk_session="))
        .unwrap();
    assert!(session_cookie_hdr.contains("HttpOnly"));
    assert!(session_cookie_hdr.contains("Secure"));
    assert!(session_cookie_hdr.contains("SameSite=Lax"));
    assert!(session_cookie_hdr.contains("Max-Age=34560000"));

    let db_row = sqlx::query(
        r#"
        SELECT id, expires_at, remember_me, token_hash
        FROM user_sessions
        WHERE user_id = $1
        ORDER BY id DESC
        LIMIT 1
        "#,
    )
    .bind(uid)
    .fetch_one(&pool)
    .await
    .unwrap();
    let session_id: i64 = db_row.get("id");
    let expires_at: Option<chrono::DateTime<Utc>> = db_row.get("expires_at");
    let stored_hash: Vec<u8> = db_row.get("token_hash");
    assert!(expires_at.is_none());
    assert!(db_row.get::<bool, _>("remember_me"));
    assert_eq!(stored_hash.len(), 32);
    assert_ne!(hex::encode(&stored_hash), session_token);

    let old_time = Utc::now() - Duration::hours(2);
    sqlx::query("UPDATE user_sessions SET last_seen_at = $2 WHERE id = $1")
        .bind(session_id)
        .bind(old_time)
        .execute(&pool)
        .await
        .unwrap();
    let (_, hash_hex) = rdk_backend::service::auth_service::hash_raw_token(&session_token).unwrap();
    redis.del(&format!("rdk:sess:{hash_hex}")).await;

    let me_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/auth/me")
                .header(
                    COOKIE,
                    format!("rdk_session={session_token}; rdk_csrf={csrf_token}"),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(me_resp.status(), StatusCode::OK);
    let (renewed_cookies, _, _) = extract_cookies(me_resp.headers());
    assert!(
        renewed_cookies
            .iter()
            .any(|c| c.starts_with("rdk_session=") && c.contains("Max-Age=34560000"))
    );

    sqlx::query(r#"DELETE FROM "user" WHERE uid = $1"#)
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn standard_session_expires_after_24_hours_and_logout_revokes_immediately() {
    let redis_url = test_redis_url();
    let (app, pool, _redis) = setup_app(false, Some(&redis_url), 10).await;
    let pw_hash = hash_password("secret456".to_string()).await.unwrap();
    let uid = seed_user(&pool, "auth_std_user", &pw_hash, "02").await;

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header("content-type", "application/json")
                .extension(peer_addr("10.0.0.2"))
                .body(Body::from(
                    json!({
                        "username": "auth_std_user",
                        "password": "secret456",
                        "remember_me": false
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let (raw_cookies, session_token, csrf_token) = extract_cookies(resp.headers());
    let session_token = session_token.unwrap();
    let csrf_token = csrf_token.unwrap();
    assert!(
        raw_cookies
            .iter()
            .any(|c| c.starts_with("rdk_session=") && c.contains("Max-Age=86400") && !c.contains("Secure"))
    );

    let db_row = sqlx::query(
        r#"
        SELECT id, created_at, expires_at
        FROM user_sessions
        WHERE user_id = $1
        ORDER BY id DESC
        LIMIT 1
        "#,
    )
    .bind(uid)
    .fetch_one(&pool)
    .await
    .unwrap();
    let created_at: chrono::DateTime<Utc> = db_row.get("created_at");
    let expires_at: chrono::DateTime<Utc> = db_row.get("expires_at");
    let diff = (expires_at - created_at).num_minutes();
    assert!((1438..=1442).contains(&diff));

    let no_csrf = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/logout")
                .header(
                    COOKIE,
                    format!("rdk_session={session_token}; rdk_csrf={csrf_token}"),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(no_csrf.status(), StatusCode::FORBIDDEN);

    let bad_origin = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/logout")
                .header(ORIGIN, "https://evil.example")
                .header("x-csrf-token", &csrf_token)
                .header(
                    COOKIE,
                    format!("rdk_session={session_token}; rdk_csrf={csrf_token}"),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_origin.status(), StatusCode::FORBIDDEN);

    let logout_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/logout")
                .header("x-csrf-token", &csrf_token)
                .header(
                    COOKIE,
                    format!("rdk_session={session_token}; rdk_csrf={csrf_token}"),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(logout_resp.status(), StatusCode::NO_CONTENT);

    let reuse = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/auth/me")
                .header(COOKIE, format!("rdk_session={session_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reuse.status(), StatusCode::UNAUTHORIZED);

    let login2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header("content-type", "application/json")
                .extension(peer_addr("10.0.0.2"))
                .body(Body::from(
                    json!({
                        "username": "auth_std_user",
                        "password": "secret456",
                        "remember_me": false
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let (_, token2, _) = extract_cookies(login2.headers());
    let token2 = token2.unwrap();
    let (hash2, hash2_hex) = rdk_backend::service::auth_service::hash_raw_token(&token2).unwrap();
    sqlx::query("UPDATE user_sessions SET expires_at = NOW() - INTERVAL '1 minute' WHERE token_hash = $1")
        .bind(hash2.as_slice())
        .execute(&pool)
        .await
        .unwrap();
    let redis = RedisCache::connect(Some(&redis_url)).await;
    redis.del(&format!("rdk:sess:{hash2_hex}")).await;

    let expired = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/auth/me")
                .header(COOKIE, format!("rdk_session={token2}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(expired.status(), StatusCode::UNAUTHORIZED);

    sqlx::query(r#"DELETE FROM "user" WHERE uid = $1"#)
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn legacy_bcrypt_password_upgrades_to_argon2id() {
    let redis_url = test_redis_url();
    let (app, pool, _redis) = setup_app(false, Some(&redis_url), 10).await;
    let legacy_hash = bcrypt::hash("legacy-pass", 6).unwrap();
    let uid = seed_user(&pool, "auth_bcrypt_user", &legacy_hash, "admin").await;

    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header("content-type", "application/json")
                .extension(peer_addr("10.0.0.3"))
                .body(Body::from(
                    json!({
                        "username": "auth_bcrypt_user",
                        "password": "legacy-pass",
                        "remember_me": false
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    let updated_hash: String = sqlx::query_scalar(r#"SELECT password FROM "user" WHERE uid = $1"#)
        .bind(uid)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(updated_hash.starts_with("$argon2id$"));

    sqlx::query(r#"DELETE FROM "user" WHERE uid = $1"#)
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn login_rate_limits_with_and_without_redis() {
    let (app, _pool, _redis) = setup_app(false, Some("redis://127.0.0.1:1"), 2).await;

    for _ in 0..2 {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/auth/login")
                    .header("content-type", "application/json")
                    .extension(peer_addr("10.0.9.9"))
                    .body(Body::from(
                        json!({
                            "username": "missing_rl_user",
                            "password": "wrong",
                            "remember_me": false
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    }

    let blocked = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header("content-type", "application/json")
                .extension(peer_addr("10.0.9.9"))
                .body(Body::from(
                    json!({
                        "username": "missing_rl_user",
                        "password": "wrong",
                        "remember_me": false
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(blocked.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(blocked.headers().get(RETRY_AFTER).is_some());
}

#[tokio::test]
async fn password_reset_endpoints_are_disabled() {
    let redis_url = test_redis_url();
    let (app, _pool, _redis) = setup_app(false, Some(&redis_url), 10).await;

    for (method, uri) in [
        ("POST", "/api/auth/forgot-password"),
        ("POST", "/api/auth/reset-password"),
        ("GET", "/forgot_password"),
        ("POST", "/forgot_password"),
        ("GET", "/reset_password/sample-token"),
        ("POST", "/reset_password/sample-token"),
    ] {
        let resp = app
            .clone()
            .oneshot(Request::builder().method(method).uri(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::GONE, "expected 410 for {method} {uri}");
        let body = read_json(resp).await;
        assert_eq!(body["error"], "password_reset_disabled");
    }
}
