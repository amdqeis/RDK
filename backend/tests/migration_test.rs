use std::net::{IpAddr, SocketAddr};

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::header::{CONTENT_TYPE, COOKIE, SET_COOKIE};
use axum::http::{Request, StatusCode};
use chrono::NaiveDate;
use http_body_util::BodyExt;
use rdk_backend::config::AppConfig;
use rdk_backend::migration::{
    audit_legacy_database, migrate_legacy_database, upgrade_legacy_database_in_place,
    verify_migrated_database,
};
use rdk_backend::repository::redis::RedisCache;
use serde_json::{Value, json};
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use tower::ServiceExt;

const SRC_SCHEMA: &str = "rdk_legacy_src_test";
const DST_SCHEMA: &str = "rdk_migrated_dst_test";

fn test_db_url() -> String {
    std::env::var("TEST_DATABASE_URL")
        .unwrap_or_else(|_| "postgresql://key@127.0.0.1:5432/rdk_test".to_string())
}

fn peer_addr(ip: &str) -> ConnectInfo<SocketAddr> {
    ConnectInfo(SocketAddr::new(ip.parse::<IpAddr>().unwrap(), 12345))
}

async fn connect_schema(schema: &str) -> PgPool {
    let s = schema.to_string();
    PgPoolOptions::new()
        .max_connections(8)
        .after_connect(move |conn, _| {
            let s = s.clone();
            Box::pin(async move {
                sqlx::query(&format!("SET search_path TO \"{s}\", public"))
                    .execute(conn)
                    .await?;
                Ok(())
            })
        })
        .connect(&test_db_url())
        .await
        .expect("connect schema pool")
}

async fn recreate_schemas(admin: &PgPool) {
    sqlx::query("CREATE EXTENSION IF NOT EXISTS pg_trgm")
        .execute(admin)
        .await
        .expect("ensure pg_trgm");
    for s in [SRC_SCHEMA, DST_SCHEMA] {
        sqlx::query(&format!("DROP SCHEMA IF EXISTS \"{s}\" CASCADE"))
            .execute(admin)
            .await
            .expect("drop schema");
        sqlx::query(&format!("CREATE SCHEMA \"{s}\""))
            .execute(admin)
            .await
            .expect("create schema");
    }
}

async fn seed_legacy_schema(pool: &PgPool) {
    // Exact legacy SQLAlchemy DDL from model.py (nullable columns, narrow VARCHAR,
    // FK without ON DELETE CASCADE, plus legacy password_reset_token table).
    sqlx::raw_sql(
        r#"
        CREATE TABLE "user" (
            uid SERIAL PRIMARY KEY,
            email VARCHAR(120),
            username VARCHAR(80) UNIQUE NOT NULL,
            password VARCHAR NOT NULL,
            role VARCHAR(10) DEFAULT '00'
        );
        CREATE TABLE password_reset_token (
            id SERIAL PRIMARY KEY,
            user_id INTEGER NOT NULL REFERENCES "user"(uid),
            token VARCHAR(100) UNIQUE NOT NULL,
            created_at TIMESTAMP,
            expires_at TIMESTAMP NOT NULL,
            used BOOLEAN DEFAULT FALSE
        );
        CREATE TABLE family (
            id SERIAL PRIMARY KEY,
            kk CHAR(16) UNIQUE,
            address VARCHAR(200),
            rt VARCHAR(5),
            rw VARCHAR(5),
            kb VARCHAR(20),
            status_hamil BOOLEAN DEFAULT FALSE,
            disability BOOLEAN DEFAULT FALSE,
            putus_sekolah BOOLEAN DEFAULT FALSE
        );
        CREATE TABLE person (
            id SERIAL PRIMARY KEY,
            name VARCHAR(100),
            nik CHAR(16) UNIQUE,
            dob DATE,
            gender VARCHAR(10),
            disability VARCHAR(30),
            pendidikan VARCHAR(50),
            family_id CHAR(16) REFERENCES family(kk),
            status VARCHAR(20) DEFAULT 'Anak',
            menikah VARCHAR(20) DEFAULT 'Belum Menikah',
            pekerjaan VARCHAR(50) DEFAULT 'Belum Bekerja'
        );
        "#,
    )
    .execute(pool)
    .await
    .expect("create legacy tables");

    let bcrypt_hash = bcrypt::hash("legacy-secret", 6).expect("hash legacy password");
    sqlx::query(
        r#"
        INSERT INTO "user" (uid, email, username, password, role) VALUES
            (1, 'super@example.test', 'legacy_super', $1, 'superadmin'),
            (2, 'admin@example.test', 'legacy_admin', $1, 'admin'),
            (3, NULL, 'legacy_rw1', $1, '1'),
            (4, 'rw02@example.test', 'legacy_rw02', $1, '02'),
            (5, NULL, 'legacy_inactive', $1, '00')
        "#,
    )
    .bind(&bcrypt_hash)
    .execute(pool)
    .await
    .expect("seed legacy users");

    // Seed families covering legacy quirks:
    // - Family 1: leading zero KK, rw='1.0', rt='3.0', kb='lud', corrupted disability=true (no disabled member)
    // - Family 2: kb='Iud', rt=NULL, address=NULL, putus_sekolah=false (but member has 'Tidak Sekolah')
    // - Family 3: kb='Tidak', rt='', rw='2', empty 0-member family
    // - Family 4: kb='KB Tradisional', headless non-empty family with 'Mow' sibling coverage
    // - Family 5: kb='Mow', status_hamil=NULL
    // - Family 6: kb='Mop'
    sqlx::query(
        r#"
        INSERT INTO family (id, kk, address, rt, rw, kb, status_hamil, disability, putus_sekolah) VALUES
            (10, '0123456789012345', '  Jl. Legacy 1  ', '3.0', '1.0', 'lud', TRUE, TRUE, FALSE),
            (11, '3273010101010002', NULL, NULL, '01', 'Iud', FALSE, FALSE, FALSE),
            (12, '3273010101010003', 'Jl. Kosong', '', '2', 'Tidak', FALSE, TRUE, TRUE),
            (13, '3273010101010004', 'Jl. Tanpa Kepala', '5', '02', 'KB Tradisional', FALSE, FALSE, FALSE),
            (14, '3273010101010005', 'Jl. MOW', '01', '03', 'Mow', NULL, FALSE, FALSE),
            (15, '3273010101010006', 'Jl. MOP', '02', '04', 'Mop', FALSE, FALSE, FALSE)
        "#,
    )
    .execute(pool)
    .await
    .expect("seed legacy families");

    sqlx::query(
        r#"
        INSERT INTO person (id, name, nik, dob, gender, disability, pendidikan, family_id, status, menikah, pekerjaan) VALUES
            (100, 'Budi Legacy', '0012345678901234', '1990-01-01', 'laki-laki', 'tidak', 'S1', '0123456789012345', 'Kepala Keluarga', ' Menikah', 'Belum Bekerja'),
            (101, 'Siti Legacy', '0012345678901235', '1995-05-10', 'P', 'Tidak', 'SMA', '0123456789012345', 'Istri', NULL, NULL),
            (102, 'Balita Legacy', '0012345678901236', '2024-06-01', 'L', 'tidak', 'Belum Sekolah', '0123456789012345', NULL, 'Belum Menikah', 'Belum Bekerja'),
            (103, 'Netra Legacy', '3273010101012001', '2010-05-10', 'perempuan', 'netra', 'Tidak Sekolah', '3273010101010002', 'Kepala Keluarga', 'Belum Menikah', 'Pedagang'),
            (104, 'Lansia Legacy', '3273010101014001', '1960-01-01', 'Laki', 'Netra', 'Putus Sekolah', '3273010101010004', 'Kakek', 'Cerai', 'Pensiunan'),
            (105, 'Mow Head', '3273010101015001', '1988-05-10', 'Perempuan', 'Disabilitas Daksa', 'SMA', '3273010101010005', 'Kepala Keluarga', 'Menikah', 'Wiraswasta'),
            (106, 'Mop Head', '3273010101016001', '1985-05-10', 'Laki-laki', 'Tidak', 'S2', '3273010101010006', 'Kepala Keluarga', 'Menikah', 'PNS/BUMN')
            ,(107, 'Category Regression One', '3273010101017001', '1990-01-01', 'Laki-laki', 'Tidak', 'Diploma III', '0123456789012345', 'Anak', 'Menikah', 'Belum bekerja')
            ,(108, 'Category Regression Two', '3273010101017002', '1990-01-01', 'Laki-laki', 'Tidak', 'Diploma III', '0123456789012345', 'Anak', 'Menikah', 'Belum bekerja')
            ,(109, 'Category Regression Three', '3273010101017003', '1990-01-01', 'Laki-laki', 'Tidak', 'Diploma III', '0123456789012345', 'Anak', 'Menikah', 'Belum bekerja')
            ,(110, 'Category Regression Four', '3273010101017004', '1990-01-01', 'Laki-laki', 'Tidak', 'Diploma III', '0123456789012345', 'Anak', 'Menikah', 'Pelaut')
        "#,
    )
    .execute(pool)
    .await
    .expect("seed legacy persons");
}

async fn read_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

#[tokio::test]
async fn legacy_migration_audits_blocks_bad_rows_migrates_verifies_and_serves_api() {
    let admin = PgPoolOptions::new()
        .max_connections(2)
        .connect(&test_db_url())
        .await
        .expect("connect test pg");
    recreate_schemas(&admin).await;

    let src_pool = connect_schema(SRC_SCHEMA).await;
    let dst_pool = connect_schema(DST_SCHEMA).await;
    seed_legacy_schema(&src_pool).await;

    let ref_date = NaiveDate::from_ymd_opt(2026, 5, 10).unwrap();

    // 1. Deliberate blocking error (15-digit NIK + NULL family_id allowed by legacy DDL) must block migration
    sqlx::query(
        r#"
        INSERT INTO person (id, name, nik, dob, gender, disability, pendidikan, family_id, status, menikah, pekerjaan)
        VALUES (999, 'Invalid Row', '123456789012345', '2000-01-01', 'Laki-laki', 'Tidak', 'SMA', NULL, 'Anak', 'Belum Menikah', 'Belum bekerja')
        "#,
    )
    .execute(&src_pool)
    .await
    .unwrap();

    let bad_audit = audit_legacy_database(&src_pool).await.unwrap();
    assert!(!bad_audit.ready_to_migrate);
    assert!(bad_audit.total_blocking_errors >= 2);
    let err = migrate_legacy_database(&src_pool, &dst_pool, ref_date)
        .await
        .expect_err("migration must fail when blocking errors exist");
    assert!(err.to_string().contains("pemblokir"));

    let dst_tables: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::bigint FROM information_schema.tables WHERE table_schema = current_schema()",
    )
    .fetch_one(&dst_pool)
    .await
    .unwrap();
    assert_eq!(dst_tables, 0, "target schema must stay untouched when audit fails");

    // 2. Remove bad row, run full audit -> migrate -> verify
    sqlx::query("DELETE FROM person WHERE id = 999")
        .execute(&src_pool)
        .await
        .unwrap();

    let clean_audit = audit_legacy_database(&src_pool).await.unwrap();
    assert!(clean_audit.ready_to_migrate, "errors: {:?}", clean_audit.blocking_errors);
    assert_eq!(clean_audit.structural_warnings.inactive_role_00_users, 1);
    assert_eq!(clean_audit.structural_warnings.empty_families, 1);
    assert_eq!(clean_audit.structural_warnings.headless_families, 1);
    assert!(clean_audit.normalization_fixes.recomputed_disability_fixes >= 2);
    assert!(clean_audit.normalization_fixes.recomputed_putus_sekolah_fixes >= 2);
    assert!(clean_audit.normalization_fixes.family_kb_normalized >= 5);
    assert!(clean_audit.normalization_fixes.person_menikah_normalized >= 2);

    let exec_report = migrate_legacy_database(&src_pool, &dst_pool, ref_date)
        .await
        .expect("migrate legacy database");
    assert!(exec_report.migrated);
    assert!(exec_report.verification.passed, "diagnostics: {:?}", exec_report.verification.diagnostics);
    assert!(exec_report.verification.checks.row_counts_match);
    assert!(exec_report.verification.checks.pk_and_natural_keys_match);
    assert!(exec_report.verification.checks.zero_orphan_persons);
    assert!(exec_report.verification.checks.family_flags_consistent);
    assert!(exec_report.verification.checks.canonical_enums_only);
    assert!(exec_report.verification.checks.cascade_constraints_present);
    assert!(exec_report.verification.checks.sequences_synchronized);
    assert!(exec_report.verification.checks.all_13_reports_match);
    assert!(exec_report.verification.checks.dashboard_summary_matches);
    let category_counts: (i64, i64) = sqlx::query_as("SELECT COUNT(*) FILTER (WHERE pendidikan = 'Diploma III'), COUNT(*) FILTER (WHERE pekerjaan = 'Pelaut') FROM person")
        .fetch_one(&dst_pool).await.unwrap();
    assert_eq!(category_counts, (4, 1));
    let category_values: Vec<(String, String)> = sqlx::query_as("SELECT pendidikan, pekerjaan FROM person WHERE id BETWEEN 107 AND 110 ORDER BY id")
        .fetch_all(&dst_pool).await.unwrap();
    assert_eq!(category_values, vec![("Diploma III".into(), "Belum bekerja".into()); 3].into_iter().chain(std::iter::once(("Diploma III".into(), "Pelaut".into()))).collect::<Vec<_>>());

    // Ensure idempotent re-verify still passes and source data was untouched
    let reverify = verify_migrated_database(&src_pool, &dst_pool, ref_date).await.unwrap();
    assert!(reverify.passed);
    let src_kb_raw: String = sqlx::query_scalar("SELECT kb FROM family WHERE id = 10")
        .fetch_one(&src_pool)
        .await
        .unwrap();
    assert_eq!(src_kb_raw, "lud", "source DB must never be mutated");

    // 3. Re-running migrate on non-empty target must refuse overwrite
    let overwrite_err = migrate_legacy_database(&src_pool, &dst_pool, ref_date)
        .await
        .expect_err("must refuse overwriting non-empty target");
    assert!(overwrite_err.to_string().contains("tidak kosong"));

    // 4. Mount full Rust Axum API on migrated target schema
    let app = rdk_backend::build_router(rdk_backend::build_state(
        AppConfig {
            cookie_secure: false,
            cors_origin: Some("http://localhost:5173".to_string()),
            ..AppConfig::default()
        },
        dst_pool.clone(),
        RedisCache::disabled(),
    ));

    // Legacy bcrypt user login succeeds and upgrades password to Argon2id
    let login_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header(CONTENT_TYPE, "application/json")
                .extension(peer_addr("10.30.0.1"))
                .body(Body::from(
                    json!({ "username": "legacy_admin", "password": "legacy-secret", "remember_me": false }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login_resp.status(), StatusCode::OK);
    let mut sess = String::new();
    let mut csrf = String::new();
    for val in login_resp.headers().get_all(SET_COOKIE) {
        let pair = val.to_str().unwrap().split(';').next().unwrap();
        if let Some(v) = pair.strip_prefix("rdk_session=") {
            sess = v.to_string();
        } else if let Some(v) = pair.strip_prefix("rdk_csrf=") {
            csrf = v.to_string();
        }
    }
    let cookie = format!("rdk_session={sess}; rdk_csrf={csrf}");

    let upgraded_hash: String = sqlx::query_scalar(r#"SELECT password FROM "user" WHERE username = 'legacy_admin'"#)
        .fetch_one(&dst_pool)
        .await
        .unwrap();
    assert!(upgraded_hash.starts_with("$argon2id$"));

    // Verification must still pass after legacy bcrypt password upgraded to Argon2id
    let post_login_verify = verify_migrated_database(&src_pool, &dst_pool, ref_date)
        .await
        .unwrap();
    assert!(
        post_login_verify.passed,
        "verify failed after bcrypt->argon2id login upgrade: {:?}",
        post_login_verify.diagnostics
    );

    // Inactive legacy role '00' cannot log in
    let inactive_login = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header(CONTENT_TYPE, "application/json")
                .extension(peer_addr("10.30.0.2"))
                .body(Body::from(
                    json!({ "username": "legacy_inactive", "password": "legacy-secret" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(inactive_login.status(), StatusCode::FORBIDDEN);

    // Dashboard summary + all 13 reports return 200 OK
    let dash = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/dashboard/summary?reference_date=2026-05-10")
                .header(COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dash.status(), StatusCode::OK);
    let dash_json = read_json(dash).await;
    assert_eq!(dash_json["totals"]["persons"], 11);
    assert_eq!(dash_json["totals"]["households_with_members"], 5);

    for slug in [
        "all-data", "pus", "ibu-hamil", "balita", "remaja", "lansia",
        "kelompok-balita", "kelompok-remaja", "kelompok-usia-subur",
        "kelompok-usia-lansia", "kelompok-kb", "keluarga-disabilitas",
        "keluarga-putus-sekolah",
    ] {
        let r = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri(format!("/api/{slug}?reference_date=2026-05-10"))
                    .header(COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK, "report {slug} failed");
    }

    // Export CSV & XLSX work on migrated dataset
    for uri in [
        "/api/export/all-data.xlsx?reference_date=2026-05-10",
        "/api/export/all-data?format=csv&reference_date=2026-05-10",
    ] {
        let exp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri(uri)
                    .header(COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(exp.status(), StatusCode::OK, "export failed for {uri}");
    }

    // Deleting migrated family cascades to persons cleanly
    let del = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri("/api/families/15")
                .header(COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del.status(), StatusCode::NO_CONTENT);
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM person WHERE family_id = '3273010101010006'")
        .fetch_one(&dst_pool)
        .await
        .unwrap();
    assert_eq!(left, 0);

    // Creating a new family succeeds with sequence > max migrated ID
    let create = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/families")
                .header(CONTENT_TYPE, "application/json")
                .header(COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::from(
                    json!({
                        "kk": "3273999999990001", "rw": "01", "rt": "09", "address": "Jl. Baru", "kb": "Pil", "status_hamil": false,
                        "kepala": {
                            "name": "Warga Baru", "nik": "3273999999990002", "dob": "1992-01-01",
                            "gender": "Laki-laki", "disability": "Tidak", "pendidikan": "S1",
                            "menikah": "Menikah", "pekerjaan": "Wiraswasta"
                        }
                    }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create.status(), StatusCode::CREATED);
    let created_json = read_json(create).await;
    assert!(created_json["family"]["id"].as_i64().unwrap() > 15);
    assert!(created_json["members"][0]["id"].as_i64().unwrap() > 106);

    src_pool.close().await;
    dst_pool.close().await;
    for s in [SRC_SCHEMA, DST_SCHEMA] {
        sqlx::query(&format!("DROP SCHEMA IF EXISTS \"{s}\" CASCADE"))
            .execute(&admin)
            .await
            .unwrap();
    }
    admin.close().await;
}

#[tokio::test]
async fn legacy_upgrade_in_place_preserves_backup_and_serves_api() {
    const INPLACE_SCHEMA: &str = "rdk_legacy_inplace_test";
    let admin = PgPoolOptions::new()
        .max_connections(2)
        .connect(&test_db_url())
        .await
        .expect("connect test pg");
    sqlx::query("CREATE EXTENSION IF NOT EXISTS pg_trgm")
        .execute(&admin)
        .await
        .expect("ensure pg_trgm");
    sqlx::query(&format!("DROP SCHEMA IF EXISTS \"{INPLACE_SCHEMA}\" CASCADE"))
        .execute(&admin)
        .await
        .unwrap();
    sqlx::query(&format!("CREATE SCHEMA \"{INPLACE_SCHEMA}\""))
        .execute(&admin)
        .await
        .unwrap();

    let pool = connect_schema(INPLACE_SCHEMA).await;
    seed_legacy_schema(&pool).await;
    let ref_date = NaiveDate::from_ymd_opt(2026, 5, 10).unwrap();

    let report = upgrade_legacy_database_in_place(&pool, ref_date)
        .await
        .expect("upgrade legacy database in place");
    assert!(report.migrated);
    assert!(report.verification.passed, "diagnostics: {:?}", report.verification.diagnostics);
    assert!(report.verification.checks.cascade_constraints_present);
    assert!(report.verification.checks.sequences_synchronized);
    assert!(report.verification.checks.all_13_reports_match);
    assert!(report.verification.checks.dashboard_summary_matches);

    // Backup tables retain raw legacy values
    let backup_kb: String = sqlx::query_scalar("SELECT kb FROM _legacy_backup_family WHERE id = 10")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(backup_kb, "lud");

    // Re-running upgrade-in-place must refuse overwriting backup tables
    let dup_err = upgrade_legacy_database_in_place(&pool, ref_date)
        .await
        .expect_err("must refuse re-running upgrade-in-place");
    assert!(
        dup_err.to_string().contains("backup"),
        "unexpected error: {dup_err}"
    );

    // Cascading delete works after in-place FK replacement
    sqlx::query("DELETE FROM family WHERE id = 15")
        .execute(&pool)
        .await
        .unwrap();
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*)::bigint FROM person WHERE family_id = '3273010101010006'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 0);

    pool.close().await;
    sqlx::query(&format!("DROP SCHEMA IF EXISTS \"{INPLACE_SCHEMA}\" CASCADE"))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
}
