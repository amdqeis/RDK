use std::time::Duration;

use axum::Router;
use axum::extract::Path;
use axum::http::HeaderValue;
use axum::response::Redirect;
use axum::routing::{any, get};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tower_http::cors::{AllowHeaders, AllowMethods, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

pub mod config;
pub mod domain;
pub mod error;
pub mod handler;
pub mod migration;
pub mod repository;
pub mod routes;
pub mod service;
pub mod state;

use config::AppConfig;
use repository::auth_repo::AuthRepo;
use repository::family_repo::FamilyRepo;
use repository::health_repo::HealthRepo;
use repository::redis::RedisCache;
use repository::report_repo::ReportRepo;
use service::auth_service::AuthService;
use service::export_service::ExportService;
use service::family_service::FamilyService;
use service::health_service::HealthService;
use service::report_service::ReportService;
use service::template_service::TemplateService;
use state::AppState;

pub async fn build_pool(config: &AppConfig) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(config.db_max_connections)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&config.database_url)
        .await
}

pub async fn run_migrations(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(pool).await
}

pub fn build_state(config: AppConfig, pool: PgPool, redis: RedisCache) -> AppState {
    let health_repo = HealthRepo::new(pool.clone(), redis.clone());
    let health_service = HealthService::new(health_repo);
    let auth_repo = AuthRepo::new(
        pool.clone(),
        redis.clone(),
        config.login_rate_limit_max,
        config.login_rate_limit_ip_max,
        config.login_rate_limit_window_secs,
    );
    let auth_service = AuthService::new(auth_repo);
    let family_repo = FamilyRepo::new(pool.clone());
    let family_service = FamilyService::new(family_repo, redis.clone(), config.upload_max_bytes);
    let template_service = TemplateService::new(config.template_dir.clone());
    let report_repo = ReportRepo::new(pool);
    let report_service = ReportService::new(report_repo.clone(), redis);
    let export_service = ExportService::new(report_repo);

    AppState {
        config,
        health_service,
        auth_service,
        family_service,
        template_service,
        report_service,
        export_service,
    }
}

async fn legacy_download_redirect(Path(filename): Path<String>) -> Redirect {
    Redirect::temporary(&format!("/api/templates/{filename}"))
}

async fn legacy_logout_redirect() -> Redirect {
    Redirect::temporary("/login")
}

pub fn build_router(state: AppState) -> Router {
    let config = state.config.clone();
    let api = routes::api_router(state.clone());

    let mut router = Router::new()
        .nest("/api", api)
        .route("/download/{filename}", get(legacy_download_redirect))
        .route("/logout", get(legacy_logout_redirect))
        .route(
            "/forgot_password",
            any(handler::auth::password_reset_disabled),
        )
        .route(
            "/reset_password/{token}",
            any(handler::auth::password_reset_disabled),
        )
        .with_state(state);

    if config.static_dir.is_dir() {
        let index_file = config.static_dir.join("index.html");
        let spa_index = ServeFile::new(&index_file);
        let static_service =
            ServeDir::new(&config.static_dir).not_found_service(ServeFile::new(index_file));
        router = router
            .route_service("/login", spa_index.clone())
            .route_service("/login/{*rest}", spa_index.clone())
            .route_service("/dashboard", spa_index.clone())
            .route_service("/dashboard/{*rest}", spa_index.clone())
            .route_service("/hasil-data", spa_index.clone())
            .route_service("/input-data", spa_index.clone())
            .route_service("/manual-input", spa_index.clone())
            .route_service("/excel-upload", spa_index.clone())
            .route_service("/page/{page_num}", spa_index)
            .fallback_service(static_service);
    }

    let router = router.layer(TraceLayer::new_for_http());

    if let Some(origin) = config
        .cors_origin
        .as_deref()
        .and_then(|value| value.parse::<HeaderValue>().ok())
    {
        router.layer(
            CorsLayer::new()
                .allow_origin(origin)
                .allow_credentials(true)
                .allow_methods(AllowMethods::mirror_request())
                .allow_headers(AllowHeaders::mirror_request()),
        )
    } else {
        router
    }
}
