use std::env;
use std::path::{Path, PathBuf};

const DEFAULT_HOST: &str = "127.0.0.1";
const DEFAULT_PORT: u16 = 3000;
const DEFAULT_DATABASE_URL: &str = "postgresql://postgres@127.0.0.1:5432/rdk_dev";
const DEFAULT_DB_MAX_CONNECTIONS: u32 = 20;
const DEFAULT_REDIS_URL: &str = "redis://127.0.0.1:6379";
const DEFAULT_STATIC_DIR: &str = "frontend/dist";
const DEFAULT_STATIC_DIR_FALLBACK: &str = "../frontend/dist";
const DEFAULT_TEMPLATE_DIR: &str = "assets/templates";
const DEFAULT_TEMPLATE_DIR_FALLBACK: &str = "../assets/templates";
const DEFAULT_CORS_ORIGIN: &str = "http://localhost:5173";
const DEFAULT_COOKIE_SAME_SITE: &str = "Lax";
const DEFAULT_UPLOAD_MAX_BYTES: usize = 16 * 1024 * 1024;
const DEFAULT_LOGIN_RATE_LIMIT_MAX: u64 = 10;
const DEFAULT_LOGIN_RATE_LIMIT_IP_MAX: u64 = 30;
const DEFAULT_LOGIN_RATE_LIMIT_WINDOW_SECS: u64 = 900;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub database_url: String,
    pub db_max_connections: u32,
    pub redis_url: Option<String>,
    pub static_dir: PathBuf,
    pub template_dir: PathBuf,
    pub cors_origin: Option<String>,
    pub cookie_secure: bool,
    pub cookie_same_site: String,
    pub upload_max_bytes: usize,
    pub login_rate_limit_max: u64,
    pub login_rate_limit_ip_max: u64,
    pub login_rate_limit_window_secs: u64,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            host: DEFAULT_HOST.to_string(),
            port: DEFAULT_PORT,
            database_url: DEFAULT_DATABASE_URL.to_string(),
            db_max_connections: DEFAULT_DB_MAX_CONNECTIONS,
            redis_url: Some(DEFAULT_REDIS_URL.to_string()),
            static_dir: resolve_default_dir(DEFAULT_STATIC_DIR, DEFAULT_STATIC_DIR_FALLBACK),
            template_dir: resolve_default_dir(DEFAULT_TEMPLATE_DIR, DEFAULT_TEMPLATE_DIR_FALLBACK),
            cors_origin: Some(DEFAULT_CORS_ORIGIN.to_string()),
            cookie_secure: true,
            cookie_same_site: DEFAULT_COOKIE_SAME_SITE.to_string(),
            upload_max_bytes: DEFAULT_UPLOAD_MAX_BYTES,
            login_rate_limit_max: DEFAULT_LOGIN_RATE_LIMIT_MAX,
            login_rate_limit_ip_max: DEFAULT_LOGIN_RATE_LIMIT_IP_MAX,
            login_rate_limit_window_secs: DEFAULT_LOGIN_RATE_LIMIT_WINDOW_SECS,
        }
    }
}

impl AppConfig {
    pub fn from_env() -> Self {
        let host = env::var("HOST").unwrap_or_else(|_| DEFAULT_HOST.to_string());
        let port = parse_env("PORT", DEFAULT_PORT);
        let database_url =
            env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.to_string());
        let db_max_connections = parse_env("DB_MAX_CONNECTIONS", DEFAULT_DB_MAX_CONNECTIONS);
        let redis_url = match env::var("REDIS_URL") {
            Ok(value) if value.trim().is_empty() => None,
            Ok(value) => Some(value),
            Err(_) => Some(DEFAULT_REDIS_URL.to_string()),
        };
        let static_dir = env::var("STATIC_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                resolve_default_dir(DEFAULT_STATIC_DIR, DEFAULT_STATIC_DIR_FALLBACK)
            });
        let template_dir = env::var("TEMPLATE_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                resolve_default_dir(DEFAULT_TEMPLATE_DIR, DEFAULT_TEMPLATE_DIR_FALLBACK)
            });
        let cors_origin = match env::var("CORS_ORIGIN") {
            Ok(value) if value.trim().is_empty() => None,
            Ok(value) => Some(value),
            Err(_) => Some(DEFAULT_CORS_ORIGIN.to_string()),
        };
        let cookie_secure = env::var("COOKIE_SECURE")
            .map(|value| !matches!(value.to_ascii_lowercase().as_str(), "false" | "0" | "no"))
            .unwrap_or(true);
        let cookie_same_site =
            env::var("COOKIE_SAME_SITE").unwrap_or_else(|_| DEFAULT_COOKIE_SAME_SITE.to_string());
        let upload_max_bytes = parse_env("UPLOAD_MAX_BYTES", DEFAULT_UPLOAD_MAX_BYTES);
        let login_rate_limit_max = parse_env("LOGIN_RATE_LIMIT_MAX", DEFAULT_LOGIN_RATE_LIMIT_MAX);
        let login_rate_limit_ip_max =
            parse_env("LOGIN_RATE_LIMIT_IP_MAX", DEFAULT_LOGIN_RATE_LIMIT_IP_MAX);
        let login_rate_limit_window_secs = parse_env(
            "LOGIN_RATE_LIMIT_WINDOW_SECS",
            DEFAULT_LOGIN_RATE_LIMIT_WINDOW_SECS,
        );

        Self {
            host,
            port,
            database_url,
            db_max_connections,
            redis_url,
            static_dir,
            template_dir,
            cors_origin,
            cookie_secure,
            cookie_same_site,
            upload_max_bytes,
            login_rate_limit_max,
            login_rate_limit_ip_max,
            login_rate_limit_window_secs,
        }
    }
}

fn resolve_default_dir(workspace_rel: &str, crate_rel: &str) -> PathBuf {
    if Path::new(workspace_rel).is_dir() {
        PathBuf::from(workspace_rel)
    } else {
        PathBuf::from(crate_rel)
    }
}

fn parse_env<T: std::str::FromStr>(key: &str, default: T) -> T {
    env::var(key)
        .ok()
        .and_then(|value| value.parse::<T>().ok())
        .unwrap_or(default)
}
