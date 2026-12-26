use std::net::{IpAddr, SocketAddr};

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::header::{CONTENT_TYPE, COOKIE, SET_COOKIE};
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use rdk_backend::config::AppConfig;
use rdk_backend::repository::redis::RedisCache;
use rdk_backend::service::auth_service::hash_password;
use serde_json::{Value, json};
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Row};
use tokio::sync::{Mutex, OnceCell};
use tower::ServiceExt;

const TEST_SCHEMA: &str = "rdk_report_test";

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

static INIT_SCHEMA: OnceCell<PgPool> = OnceCell::const_new();
static SERIAL: Mutex<()> = Mutex::const_new(());

async fn isolated_pool() -> PgPool {
    INIT_SCHEMA
        .get_or_init(|| async {
            let db_url = test_db_url();
            let admin_pool = PgPoolOptions::new()
                .max_connections(2)
                .connect(&db_url)
                .await
                .expect("connect test pg");
            sqlx::query("CREATE EXTENSION IF NOT EXISTS pg_trgm")
                .execute(&admin_pool)
                .await
                .expect("ensure pg_trgm");
            sqlx::query(&format!("DROP SCHEMA IF EXISTS {TEST_SCHEMA} CASCADE"))
                .execute(&admin_pool)
                .await
                .expect("drop old schema");
            sqlx::query(&format!("CREATE SCHEMA {TEST_SCHEMA}"))
                .execute(&admin_pool)
                .await
                .expect("create schema");
            admin_pool.close().await;

            let pool = PgPoolOptions::new()
                .max_connections(10)
                .after_connect(|conn, _| {
                    Box::pin(async move {
                        sqlx::query(&format!("SET search_path TO {TEST_SCHEMA}, public"))
                            .execute(conn)
                            .await?;
                        Ok(())
                    })
                })
                .connect(&db_url)
                .await
                .expect("connect isolated pool");

            rdk_backend::run_migrations(&pool)
                .await
                .expect("migrate isolated schema");
            pool
        })
        .await
        .clone()
}

fn build_app(pool: PgPool, redis: RedisCache, redis_url: Option<&str>) -> axum::Router {
    let config = AppConfig {
        database_url: test_db_url(),
        redis_url: redis_url.map(str::to_string),
        cookie_secure: false,
        cors_origin: Some("http://localhost:5173".to_string()),
        ..AppConfig::default()
    };
    let state = rdk_backend::build_state(config, pool, redis);
    rdk_backend::build_router(state)
}

async fn login_user(app: &axum::Router, pool: &PgPool, username: &str, role: &str) -> (String, String) {
    sqlx::query(r#"DELETE FROM "user" WHERE username = $1"#)
        .bind(username)
        .execute(pool)
        .await
        .unwrap();
    let hash = hash_password("pw123456".to_string()).await.unwrap();
    let row = sqlx::query(
        r#"INSERT INTO "user" (username, password, role) VALUES ($1, $2, $3) RETURNING uid"#,
    )
    .bind(username)
    .bind(&hash)
    .bind(role)
    .fetch_one(pool)
    .await
    .unwrap();
    let uid: i32 = row.get("uid");

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header(CONTENT_TYPE, "application/json")
                .extension(peer_addr(&format!("10.4.0.{}", uid % 200)))
                .body(Body::from(
                    json!({ "username": username, "password": "pw123456", "remember_me": false })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    let mut sess = String::new();
    let mut csrf = String::new();
    for val in resp.headers().get_all(SET_COOKIE) {
        let s = val.to_str().unwrap();
        let pair = s.split(';').next().unwrap();
        if let Some(v) = pair.strip_prefix("rdk_session=") {
            sess = v.to_string();
        } else if let Some(v) = pair.strip_prefix("rdk_csrf=") {
            csrf = v.to_string();
        }
    }
    (format!("rdk_session={sess}; rdk_csrf={csrf}"), csrf)
}

async fn read_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

async fn post_family(app: &axum::Router, cookie: &str, csrf: &str, body: Value) -> Value {
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/families")
                .header(CONTENT_TYPE, "application/json")
                .header(COOKIE, cookie)
                .header("x-csrf-token", csrf)
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED, "create family failed");
    read_json(resp).await
}

async fn get_report(app: &axum::Router, cookie: &str, uri: &str) -> Value {
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(uri)
                .header(COOKIE, cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK, "GET {uri} failed");
    read_json(resp).await
}

#[allow(clippy::too_many_arguments)]
fn p(
    name: &str,
    nik: &str,
    dob: &str,
    gender: &str,
    disability: &str,
    pendidikan: &str,
    status: Option<&str>,
    menikah: &str,
) -> Value {
    let mut obj = json!({
        "name": name,
        "nik": nik,
        "dob": dob,
        "gender": gender,
        "disability": disability,
        "pendidikan": pendidikan,
        "menikah": menikah,
        "pekerjaan": "Belum bekerja"
    });
    if let Some(s) = status {
        obj["status"] = json!(s);
    }
    obj
}

#[tokio::test]
async fn all_13_reports_units_boundaries_kb_and_cache_invalidation() {
    let _guard = SERIAL.lock().await;
    let pool = isolated_pool().await;
    let redis_url = test_redis_url();
    let redis = RedisCache::connect(Some(&redis_url)).await;
    let app = build_app(pool.clone(), redis.clone(), Some(&redis_url));

    sqlx::query("TRUNCATE TABLE user_sessions, person, family RESTART IDENTITY CASCADE")
        .execute(&pool)
        .await
        .unwrap();
    let _ = redis.invalidate_rw_cache("01").await;
    let _ = redis.invalidate_rw_cache("02").await;

    let (admin_cookie, admin_csrf) = login_user(&app, &pool, "rep_admin", "admin").await;
    let (rw1_cookie, _rw1_csrf) = login_user(&app, &pool, "rep_rw01", "01").await;

    // Reference date: 2026-05-10
    // KK1 (RW 01): Kepala (30), Istri (exactly 15 -> PUS & WUS), two balita (4y11m29d and 1y)
    post_family(
        &app,
        &admin_cookie,
        &admin_csrf,
        json!({
            "kk": "3273010101010001", "rw": "01", "rt": "01", "address": "A", "kb": "IUD", "status_hamil": true,
            "kepala": p("Kepala 1", "3273010101011001", "1996-01-01", "Laki-laki", "Tidak", "S1", None, "Menikah"),
            "istri": p("Istri 15", "3273010101011002", "2011-05-10", "Perempuan", "Tidak", "SMA", None, "Menikah"),
            "members": [
                p("Balita Hampir 5", "3273010101011003", "2021-05-11", "Laki-laki", "Tidak", "Belum Sekolah", Some("Anak"), "Belum Menikah"),
                p("Balita 1", "3273010101011004", "2025-05-10", "Perempuan", "Tidak", "Belum Sekolah", Some("Anak"), "Belum Menikah")
            ]
        }),
    )
    .await;

    // KK2 (RW 01): Boundary testers: exactly 5 (not balita), exactly 10 (remaja), exactly 25 (not remaja),
    // 24y11m (remaja), 14y11m female (not WUS), 19y married female (WUS, not remaja), 50y Istri (not PUS/WUS),
    // 59y11m (not lansia), 60y (lansia), disability + putus sekolah flags
    post_family(
        &app,
        &admin_cookie,
        &admin_csrf,
        json!({
            "kk": "3273010101010002", "rw": "01", "rt": "02", "address": "B", "kb": "Tidak Menggunakan", "status_hamil": false,
            "kepala": p("Lansia 60", "3273010101012001", "1966-05-10", "Laki-laki", "Disabilitas Netra", "SMA", None, "Menikah"),
            "istri": p("Istri 50", "3273010101012002", "1976-05-10", "Perempuan", "Tidak", "SMA", None, "Menikah"),
            "members": [
                p("Anak Tepat 5", "3273010101012003", "2021-05-10", "Laki-laki", "Tidak", "Belum Sekolah", Some("Anak"), "Belum Menikah"),
                p("Remaja Tepat 10", "3273010101012004", "2016-05-10", "Laki-laki", "Tidak", "SD", Some("Anak"), "Belum Menikah"),
                p("Bukan Remaja 25", "3273010101012005", "2001-05-10", "Laki-laki", "Tidak", "S1", Some("Anak"), "Belum Menikah"),
                p("Remaja 24", "3273010101012006", "2001-05-11", "Laki-laki", "Tidak", "Putus Sekolah", Some("Anak"), "Belum Menikah"),
                p("Perempuan 14", "3273010101012007", "2011-05-11", "Perempuan", "Tidak", "SMP", Some("Anak"), "Belum Menikah"),
                p("Menikah 19", "3273010101012008", "2007-05-10", "Perempuan", "Tidak", "SMA", Some("Anak"), "Menikah"),
                p("Hampir Lansia 59", "3273010101012009", "1966-05-11", "Laki-laki", "Tidak", "SMA", Some("Lainnya"), "Menikah")
            ]
        }),
    )
    .await;

    // KK3 (RW 02): 49y11m Istri (PUS & WUS)
    post_family(
        &app,
        &admin_cookie,
        &admin_csrf,
        json!({
            "kk": "3273010101010003", "rw": "02", "rt": "01", "address": "C", "kb": "Pil", "status_hamil": false,
            "kepala": p("Kepala RW2", "3273010101013001", "1975-01-01", "Laki-laki", "Tidak", "SMA", None, "Menikah"),
            "istri": p("Istri 49", "3273010101013002", "1976-05-11", "Perempuan", "Tidak", "SMA", None, "Menikah")
        }),
    )
    .await;

    let ref_q = "reference_date=2026-05-10";

    // 0. all-data: admin sees 3 KK & 15 orang; RW 01 sees 2 KK & 13 orang
    let all_admin = get_report(&app, &admin_cookie, "/api/all-data?page=1&page_size=10").await;
    assert_eq!(all_admin["filtered_total"], 3);
    assert_eq!(all_admin["summary"]["unit"], "orang");
    assert_eq!(all_admin["summary"]["total"], 15);
    assert_eq!(all_admin["summary"]["per_rw"]["01"], 13);
    assert_eq!(all_admin["summary"]["per_rw"]["02"], 2);
    assert_eq!(all_admin["cache_hit"], false);

    let all_admin_cached = get_report(&app, &admin_cookie, "/api/all-data?page=1&page_size=10").await;
    assert_eq!(all_admin_cached["cache_hit"], true);
    assert_eq!(all_admin_cached["summary"]["total"], 15);

    let all_rw1 = get_report(&app, &rw1_cookie, "/api/all-data?page=1&page_size=10").await;
    assert_eq!(all_rw1["filtered_total"], 2);
    assert_eq!(all_rw1["summary"]["total"], 13);
    assert!(all_rw1["summary"].get("per_rw").is_none());

    // 1. pus: KK1 (Istri 15) + KK3 (Istri 49) = 2 KK
    let pus = get_report(&app, &admin_cookie, &format!("/api/pus?{ref_q}")).await;
    assert_eq!(pus["summary"]["total"], 2);
    assert_eq!(pus["summary"]["per_rw"]["01"], 1);
    assert_eq!(pus["summary"]["per_rw"]["02"], 1);

    // 2. ibu-hamil: KK1
    let hamil = get_report(&app, &admin_cookie, "/api/ibu-hamil").await;
    assert_eq!(hamil["summary"]["total"], 1);

    // 3. balita (kk): KK1 only (two balita still 1 KK)
    let balita_kk = get_report(&app, &admin_cookie, &format!("/api/balita?{ref_q}")).await;
    assert_eq!(balita_kk["summary"]["unit"], "kk");
    assert_eq!(balita_kk["summary"]["total"], 1);

    // 4. remaja (kk): KK2 only
    let remaja_kk = get_report(&app, &admin_cookie, &format!("/api/remaja?{ref_q}")).await;
    assert_eq!(remaja_kk["summary"]["total"], 1);

    // 5. lansia (kk): KK2 only
    let lansia_kk = get_report(&app, &admin_cookie, &format!("/api/lansia?{ref_q}")).await;
    assert_eq!(lansia_kk["summary"]["total"], 1);

    // 6. kelompok-balita (orang): 2 (4y11m29d + 1y; excludes exactly 5y)
    let kel_balita = get_report(&app, &admin_cookie, &format!("/api/kelompok-balita?{ref_q}")).await;
    assert_eq!(kel_balita["summary"]["unit"], "orang");
    assert_eq!(kel_balita["summary"]["total"], 2);

    // 7. kelompok-remaja (orang): Remaja Tepat 10, Remaja 24, Perempuan 14 (unmarried 10..=24; excludes married 19 & 25)
    let kel_remaja = get_report(&app, &admin_cookie, &format!("/api/kelompok-remaja?{ref_q}")).await;
    assert_eq!(kel_remaja["summary"]["total"], 3);

    // 8. kelompok-usia-subur (orang): Istri 15, Menikah 19, Istri 49 (excludes 14y11m & 50y)
    let kel_wus = get_report(&app, &admin_cookie, &format!("/api/kelompok-usia-subur?{ref_q}")).await;
    assert_eq!(kel_wus["summary"]["total"], 3);

    // 9. kelompok-usia-lansia (orang): Lansia 60 only (excludes 59y11m)
    let kel_lansia = get_report(&app, &admin_cookie, &format!("/api/kelompok-usia-lansia?{ref_q}")).await;
    assert_eq!(kel_lansia["summary"]["total"], 1);

    // 10. kelompok-kb: IUD=1, Pil=1, tanpa_kb=1, total=3
    let kel_kb = get_report(&app, &admin_cookie, "/api/kelompok-kb").await;
    assert_eq!(kel_kb["summary"]["total"], 3);
    assert_eq!(kel_kb["summary"]["per_kb"]["IUD"], 1);
    assert_eq!(kel_kb["summary"]["per_kb"]["Pil"], 1);
    assert_eq!(kel_kb["summary"]["per_kb"]["Suntik"], 0);
    assert_eq!(kel_kb["summary"]["tanpa_kb"], 1);

    // 11 & 12. disabilitas & putus sekolah: KK2 only
    let kel_dis = get_report(&app, &admin_cookie, "/api/keluarga-disabilitas").await;
    assert_eq!(kel_dis["summary"]["total"], 1);
    let kel_ps = get_report(&app, &admin_cookie, "/api/keluarga-putus-sekolah").await;
    assert_eq!(kel_ps["summary"]["total"], 1);

    // Search synchronizes summary with filtered rows and skips cache
    let search_res = get_report(&app, &admin_cookie, "/api/all-data?search=Balita%201").await;
    assert_eq!(search_res["cache_hit"], false);
    assert_eq!(search_res["filtered_total"], 1);
    assert_eq!(search_res["summary"]["total"], 4);

    // Mutate data -> cached summary must invalidate immediately
    post_family(
        &app,
        &admin_cookie,
        &admin_csrf,
        json!({
            "kk": "3273010101010004", "rw": "01", "rt": "03", "address": "D", "kb": "Suntik", "status_hamil": false,
            "kepala": p("Baru", "3273010101014001", "1990-01-01", "Laki-laki", "Tidak", "SMA", None, "Menikah")
        }),
    )
    .await;

    let all_after_mut = get_report(&app, &admin_cookie, "/api/all-data").await;
    assert_eq!(all_after_mut["cache_hit"], false);
    assert_eq!(all_after_mut["summary"]["total"], 16);
    assert_eq!(all_after_mut["filtered_total"], 4);

    let kb_after_mut = get_report(&app, &admin_cookie, "/api/kelompok-kb").await;
    assert_eq!(kb_after_mut["summary"]["total"], 4);
    assert_eq!(kb_after_mut["summary"]["per_kb"]["Suntik"], 1);

    // Individual reports support searching by KK, RT, and RW (and exact rw/rt filters)
    let person_by_kk = get_report(&app, &admin_cookie, &format!("/api/kelompok-balita?{ref_q}&search=3273010101010001")).await;
    assert_eq!(person_by_kk["summary"]["total"], 2);
    let person_search_02 = get_report(&app, &admin_cookie, &format!("/api/kelompok-usia-subur?{ref_q}&search=02")).await;
    assert_eq!(person_search_02["summary"]["total"], 2);
    let person_by_rw = get_report(&app, &admin_cookie, &format!("/api/kelompok-usia-subur?{ref_q}&rw=02")).await;
    assert_eq!(person_by_rw["summary"]["total"], 1);
    let person_by_rt = get_report(&app, &admin_cookie, &format!("/api/kelompok-usia-subur?{ref_q}&rt=02")).await;
    assert_eq!(person_by_rt["summary"]["total"], 1);
}

#[tokio::test]
async fn app_degrades_gracefully_when_redis_is_down() {
    let _guard = SERIAL.lock().await;
    let pool = isolated_pool().await;
    let down_redis = RedisCache::connect(Some("redis://127.0.0.1:1")).await;
    let app = build_app(pool.clone(), down_redis, Some("redis://127.0.0.1:1"));

    let health = app
        .clone()
        .oneshot(Request::builder().uri("/api/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(health.status(), StatusCode::OK);
    let health_json = read_json(health).await;
    assert_eq!(health_json["database"], "up");
    assert_eq!(health_json["redis"], "degraded");

    let (cookie, _csrf) = login_user(&app, &pool, "down_admin", "admin").await;
    let report = get_report(&app, &cookie, "/api/all-data").await;
    assert_eq!(report["cache_hit"], false);
}

#[tokio::test]
async fn export_xlsx_preserves_leading_zeros_enforces_rw_and_matches_reports() {
    use std::io::Cursor;

    use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE as HDR_CT};
    use calamine::{Data, Reader, open_workbook_auto_from_rs};

    let _guard = SERIAL.lock().await;
    let pool = isolated_pool().await;
    let redis_url = test_redis_url();
    let redis = RedisCache::connect(Some(&redis_url)).await;
    let app = build_app(pool.clone(), redis, Some(&redis_url));

    sqlx::query("TRUNCATE TABLE user_sessions, person, family RESTART IDENTITY CASCADE")
        .execute(&pool)
        .await
        .unwrap();

    let (admin_cookie, admin_csrf) = login_user(&app, &pool, "exp_admin", "admin").await;
    let (rw1_cookie, _rw1_csrf) = login_user(&app, &pool, "exp_rw01", "01").await;

    post_family(
        &app,
        &admin_cookie,
        &admin_csrf,
        json!({
            "kk": "0123456789012345", "rw": "01", "rt": "02", "address": "Jl. Ekspor 1", "kb": "Tidak Menggunakan", "status_hamil": false,
            "kepala": p("Kepala RW1", "0012345678901234", "1990-01-15", "Laki-laki", "Tidak", "SMA", None, "Menikah"),
            "members": [
                p("Balita RW1", "0012345678901235", "2024-02-01", "Perempuan", "Tidak", "Belum Sekolah", Some("Anak"), "Belum Menikah")
            ]
        }),
    )
    .await;

    post_family(
        &app,
        &admin_cookie,
        &admin_csrf,
        json!({
            "kk": "3273010101018002", "rw": "02", "rt": "05", "address": "Jl. Ekspor 2", "kb": "Pil", "status_hamil": true,
            "kepala": p("Kepala RW2", "3273010101018101", "1988-06-20", "Laki-laki", "Tidak", "S1", None, "Menikah"),
            "members": [
                p("Balita RW2", "3273010101018102", "2024-03-01", "Laki-laki", "Tidak", "Belum Sekolah", Some("Anak"), "Belum Menikah")
            ]
        }),
    )
    .await;

    // Unauthenticated export rejected
    let unauth = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/export/all-data.xlsx")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    // Unknown slug rejected
    let not_found = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/export/unknown-slug")
                .header(COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(not_found.status(), StatusCode::NOT_FOUND);

    // Admin export all-data across RW 01 & RW 02
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/export/all-data.xlsx")
                .header(COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        resp.headers().get(HDR_CT).and_then(|v| v.to_str().ok()),
        Some("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet")
    );
    let disp = resp
        .headers()
        .get(CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .unwrap();
    assert!(disp.contains("RDK_all-data_SemuaRW_"));

    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let mut wb = open_workbook_auto_from_rs(Cursor::new(bytes.to_vec())).expect("open exported xlsx");
    assert_eq!(wb.sheet_names(), vec!["Ringkasan", "Data Keluarga", "Data Anggota"]);

    let fam_sheet = wb.worksheet_range("Data Keluarga").unwrap();
    assert_eq!(fam_sheet.height(), 3);
    let kks: Vec<String> = (1..fam_sheet.height())
        .map(|r| match fam_sheet.get_value((r as u32, 0)) {
            Some(Data::String(s)) => s.clone(),
            other => panic!("expected text KK, got {other:?}"),
        })
        .collect();
    assert!(kks.contains(&"0123456789012345".to_string()));
    assert!(kks.contains(&"3273010101018002".to_string()));

    let member_sheet = wb.worksheet_range("Data Anggota").unwrap();
    assert_eq!(member_sheet.height(), 5);
    let mut found_nik = false;
    let mut found_dob = false;
    for r in 1..member_sheet.height() {
        if let Some(Data::String(nik)) = member_sheet.get_value((r as u32, 4))
            && nik == "0012345678901234"
        {
            found_nik = true;
        }
        if let Some(Data::DateTime(dt)) = member_sheet.get_value((r as u32, 5))
            && let Some(date) = dt.as_datetime().map(|d| d.date())
            && date.format("%Y-%m-%d").to_string() == "2024-02-01"
        {
            found_dob = true;
        }
    }
    assert!(found_nik, "leading-zero NIK must be preserved as text");
    assert!(found_dob, "DOB must be preserved as Excel date 2024-02-01");

    // Admin export filtered to RW 01
    let rw1_admin_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/export/all-data.xlsx?rw=01")
                .header(COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rw1_admin_resp.status(), StatusCode::OK);
    let disp_rw1 = rw1_admin_resp
        .headers()
        .get(CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .unwrap();
    assert!(disp_rw1.contains("RDK_all-data_RW01_"));
    let rw1_bytes = rw1_admin_resp.into_body().collect().await.unwrap().to_bytes();
    let mut rw1_wb = open_workbook_auto_from_rs(Cursor::new(rw1_bytes.to_vec())).unwrap();
    let rw1_fam = rw1_wb.worksheet_range("Data Keluarga").unwrap();
    assert_eq!(rw1_fam.height(), 2);

    // RW 01 officer cannot export RW 02
    let rw_forbidden = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/export/all-data.xlsx?rw=02")
                .header(COOKIE, &rw1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rw_forbidden.status(), StatusCode::FORBIDDEN);

    // RW 01 officer exporting kelompok-balita gets only RW 01 rows
    let balita_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/export/kelompok-balita?reference_date=2026-05-10")
                .header(COOKIE, &rw1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(balita_resp.status(), StatusCode::OK);
    let balita_bytes = balita_resp.into_body().collect().await.unwrap().to_bytes();
    let mut balita_wb = open_workbook_auto_from_rs(Cursor::new(balita_bytes.to_vec())).unwrap();
    assert_eq!(balita_wb.sheet_names(), vec!["Ringkasan", "Data Penduduk"]);
    let balita_sheet = balita_wb.worksheet_range("Data Penduduk").unwrap();
    assert_eq!(balita_sheet.height(), 2);
    assert_eq!(
        balita_sheet.get_value((1, 0)).and_then(|v| match v {
            Data::String(s) => Some(s.as_str()),
            _ => None,
        }),
        Some("Balita RW1")
    );

    // kelompok-kb summary contains "Tidak Menggunakan"
    let kb_resp = app
        .oneshot(
            Request::builder()
                .uri("/api/export/kelompok-kb.xlsx")
                .header(COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(kb_resp.status(), StatusCode::OK);
    let kb_bytes = kb_resp.into_body().collect().await.unwrap().to_bytes();
    let mut kb_wb = open_workbook_auto_from_rs(Cursor::new(kb_bytes.to_vec())).unwrap();
    let kb_sum = kb_wb.worksheet_range("Ringkasan").unwrap();
    let has_tanpa_kb = (0..kb_sum.height()).any(|r| {
        matches!(
            kb_sum.get_value((r as u32, 0)),
            Some(Data::String(s)) if s == "Tidak Menggunakan"
        )
    });
    assert!(has_tanpa_kb, "kelompok-kb Ringkasan must include Tidak Menggunakan");
}
