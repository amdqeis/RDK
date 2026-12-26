use std::net::{IpAddr, SocketAddr};
use std::time::Instant;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::header::{CONTENT_TYPE, COOKIE, SET_COOKIE};
use axum::http::{Request, StatusCode};
use chrono::NaiveDate;
use rdk_backend::config::AppConfig;
use rdk_backend::repository::redis::RedisCache;
use rdk_backend::service::auth_service::hash_password;
use serde_json::json;
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Row};
use tower::ServiceExt;

const TEST_DB_URL: &str = "postgresql://key@127.0.0.1:5432/rdk_test";
const TEST_REDIS_URL: &str = "redis://127.0.0.1:6379";
const OPT_SCHEMA: &str = "rdk_bench_opt";
const LEGACY_SCHEMA: &str = "rdk_bench_legacy";
const ITERS: usize = 20;

async fn connect_schema(schema: &str) -> PgPool {
    let s = schema.to_string();
    PgPoolOptions::new()
        .max_connections(10)
        .after_connect(move |conn, _| {
            let s = s.clone();
            Box::pin(async move {
                sqlx::query(&format!("SET search_path TO {s}, public"))
                    .execute(conn)
                    .await?;
                Ok(())
            })
        })
        .connect(TEST_DB_URL)
        .await
        .expect("connect schema pool")
}

async fn seed_dummy_data(pool: &PgPool) {
    // 1,200 families x 5 persons = 6,000 persons across RW 01..12
    let mut tx = pool.begin().await.unwrap();
    let kb_opts = [
        "KB tradisional",
        "Kondom",
        "Pil",
        "Suntik",
        "Implan",
        "IUD",
        "MOW",
        "MOP",
        "Tidak Menggunakan",
    ];
    let dis_opts = [
        "Tidak",
        "Tidak",
        "Tidak",
        "Tidak",
        "Disabilitas Netra",
        "Disabilitas Daksa",
    ];
    let pend_opts = ["Belum Sekolah", "SD", "SMP", "SMA", "S1", "Putus Sekolah"];

    let mut fam_kks = Vec::with_capacity(1200);
    let mut fam_addrs = Vec::with_capacity(1200);
    let mut fam_rts = Vec::with_capacity(1200);
    let mut fam_rws = Vec::with_capacity(1200);
    let mut fam_kbs = Vec::with_capacity(1200);
    let mut fam_hamil = Vec::with_capacity(1200);
    let mut fam_dis = Vec::with_capacity(1200);
    let mut fam_ps = Vec::with_capacity(1200);

    let mut p_fams = Vec::with_capacity(6000);
    let mut p_names = Vec::with_capacity(6000);
    let mut p_niks = Vec::with_capacity(6000);
    let mut p_dobs = Vec::with_capacity(6000);
    let mut p_genders = Vec::with_capacity(6000);
    let mut p_dis = Vec::with_capacity(6000);
    let mut p_pend = Vec::with_capacity(6000);
    let mut p_status = Vec::with_capacity(6000);
    let mut p_menikah = Vec::with_capacity(6000);
    let mut p_job = Vec::with_capacity(6000);

    let mut person_seq = 0u64;
    for f_idx in 0..1200usize {
        let kk = format!("327301{:010}", f_idx + 1);
        let rw = format!("{:02}", (f_idx % 12) + 1);
        let rt = format!("{:02}", (f_idx % 10) + 1);
        let kb = kb_opts[f_idx % kb_opts.len()];
        let hamil = f_idx % 15 == 0;
        let mut any_dis = false;
        let mut any_ps = false;

        for m_idx in 0..5usize {
            person_seq += 1;
            let nik = format!("327302{:010}", person_seq);
            let status = match m_idx {
                0 => "Kepala Keluarga",
                1 => "Istri",
                2 => "Anak",
                3 => "Anak",
                _ => "Kakek",
            };
            let gender = match m_idx {
                0 => "Laki-laki",
                1 => "Perempuan",
                _ => {
                    if person_seq.is_multiple_of(2) {
                        "Perempuan"
                    } else {
                        "Laki-laki"
                    }
                }
            };
            let birth_year = match m_idx {
                0 => 1965 + (f_idx % 30) as i32,
                1 => 1970 + (f_idx % 30) as i32,
                2 => 2005 + (f_idx % 16) as i32,
                3 => 2020 + (f_idx % 6) as i32,
                _ => 1955 + (f_idx % 20) as i32,
            };
            let month = ((f_idx + m_idx) % 12) as u32 + 1;
            let day = ((f_idx * 3 + m_idx) % 28) as u32 + 1;
            let dob = NaiveDate::from_ymd_opt(birth_year, month, day).unwrap();
            let dis = dis_opts[(f_idx + m_idx) % dis_opts.len()];
            let pend = pend_opts[(f_idx + m_idx * 2) % pend_opts.len()];
            if dis != "Tidak" {
                any_dis = true;
            }
            if pend == "Putus Sekolah" {
                any_ps = true;
            }
            let menikah = if m_idx <= 1 || (m_idx == 2 && f_idx.is_multiple_of(5)) {
                "Menikah"
            } else {
                "Belum Menikah"
            };
            let name = match m_idx {
                0 => format!("Budi Keluarga {f_idx}"),
                1 => format!("Siti Istri {f_idx}"),
                _ => format!("Warga {person_seq}"),
            };

            p_fams.push(kk.clone());
            p_names.push(name);
            p_niks.push(nik);
            p_dobs.push(dob);
            p_genders.push(gender.to_string());
            p_dis.push(dis.to_string());
            p_pend.push(pend.to_string());
            p_status.push(status.to_string());
            p_menikah.push(menikah.to_string());
            p_job.push("Wiraswasta".to_string());
        }

        fam_kks.push(kk);
        fam_addrs.push(format!("Jl. Cipamokolan {f_idx}"));
        fam_rts.push(rt);
        fam_rws.push(rw);
        fam_kbs.push(kb.to_string());
        fam_hamil.push(hamil);
        fam_dis.push(any_dis);
        fam_ps.push(any_ps);
    }

    sqlx::query(
        r#"
        INSERT INTO family (kk, address, rt, rw, kb, status_hamil, disability, putus_sekolah)
        SELECT * FROM UNNEST(
            $1::text[], $2::text[], $3::text[], $4::text[], $5::text[],
            $6::bool[], $7::bool[], $8::bool[]
        )
        "#,
    )
    .bind(&fam_kks)
    .bind(&fam_addrs)
    .bind(&fam_rts)
    .bind(&fam_rws)
    .bind(&fam_kbs)
    .bind(&fam_hamil)
    .bind(&fam_dis)
    .bind(&fam_ps)
    .execute(&mut *tx)
    .await
    .unwrap();

    sqlx::query(
        r#"
        INSERT INTO person (
            family_id, name, nik, dob, gender, disability, pendidikan, status, menikah, pekerjaan
        )
        SELECT * FROM UNNEST(
            $1::text[], $2::text[], $3::text[], $4::date[], $5::text[],
            $6::text[], $7::text[], $8::text[], $9::text[], $10::text[]
        )
        "#,
    )
    .bind(&p_fams)
    .bind(&p_names)
    .bind(&p_niks)
    .bind(&p_dobs)
    .bind(&p_genders)
    .bind(&p_dis)
    .bind(&p_pend)
    .bind(&p_status)
    .bind(&p_menikah)
    .bind(&p_job)
    .execute(&mut *tx)
    .await
    .unwrap();

    tx.commit().await.unwrap();
    sqlx::query("ANALYZE family").execute(pool).await.unwrap();
    sqlx::query("ANALYZE person").execute(pool).await.unwrap();
}

async fn legacy_all_data(pool: &PgPool) {
    let rws = ["01", "02", "03", "04", "05", "06", "07", "08", "09", "10", "11", "12"];
    for rw in rws {
        let _: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM (SELECT f.id FROM family f JOIN person p ON p.family_id = f.kk WHERE f.rw = $1 GROUP BY f.id) t",
        )
        .bind(rw)
        .fetch_one(pool)
        .await
        .unwrap();
    }
    let fams = sqlx::query(
        "SELECT f.id, f.kk, f.rt, f.rw FROM family f JOIN person p ON p.family_id = f.kk GROUP BY f.id ORDER BY f.kk ASC LIMIT 10 OFFSET 0",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    for f in fams {
        let kk: String = f.get("kk");
        let _ = sqlx::query("SELECT id, name, status, dob FROM person WHERE family_id = $1")
            .bind(&kk)
            .fetch_all(pool)
            .await
            .unwrap();
    }
}

async fn legacy_age_family_report(pool: &PgPool, ref_date: NaiveDate, predicate: &str) {
    let rws = ["01", "02", "03", "04", "05", "06", "07", "08", "09", "10", "11", "12"];
    for rw in rws {
        let sql = format!(
            "SELECT COUNT(DISTINCT f.id) FROM family f JOIN person p ON p.family_id = f.kk WHERE {predicate} AND f.rw = $2"
        );
        let _: i64 = sqlx::query_scalar(&sql)
            .bind(ref_date)
            .bind(rw)
            .fetch_one(pool)
            .await
            .unwrap();
    }
    let sql = format!(
        "SELECT DISTINCT f.id, f.kk, f.rt, f.rw FROM family f JOIN person p ON p.family_id = f.kk WHERE {predicate} ORDER BY f.kk ASC LIMIT 10 OFFSET 0"
    );
    let fams = sqlx::query(&sql)
        .bind(ref_date)
        .fetch_all(pool)
        .await
        .unwrap();
    for f in fams {
        let kk: String = f.get("kk");
        let _ = sqlx::query("SELECT name, status FROM person WHERE family_id = $1")
            .bind(&kk)
            .fetch_all(pool)
            .await
            .unwrap();
    }
}

async fn legacy_kelompok_kb(pool: &PgPool) {
    let methods = [
        "KB tradisional", "Kondom", "Pil", "Suntik", "Implan", "IUD", "MOW", "MOP",
    ];
    for m in methods {
        let _: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM family WHERE kb = $1")
            .bind(m)
            .fetch_one(pool)
            .await
            .unwrap();
    }
    let fams = sqlx::query("SELECT id, kk, rt, rw FROM family ORDER BY kk ASC LIMIT 10 OFFSET 0")
        .fetch_all(pool)
        .await
        .unwrap();
    for f in fams {
        let kk: String = f.get("kk");
        let _ = sqlx::query("SELECT name, status FROM person WHERE family_id = $1")
            .bind(&kk)
            .fetch_all(pool)
            .await
            .unwrap();
    }
}

async fn legacy_wus(pool: &PgPool, ref_date: NaiveDate) {
    let rws = ["01", "02", "03", "04", "05", "06", "07", "08", "09", "10", "11", "12"];
    for rw in rws {
        let _: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM person p JOIN family f ON f.kk = p.family_id WHERE date_part('year', age($1, p.dob)) BETWEEN 15 AND 49 AND p.gender = 'Perempuan' AND f.rw = $2",
        )
        .bind(ref_date)
        .bind(rw)
        .fetch_one(pool)
        .await
        .unwrap();
    }
    let _ = sqlx::query(
        "SELECT p.name, p.dob, p.gender, p.disability, p.pendidikan FROM person p JOIN family f ON f.kk = p.family_id WHERE date_part('year', age($1, p.dob)) BETWEEN 15 AND 49 AND p.gender = 'Perempuan' ORDER BY p.name ASC LIMIT 10 OFFSET 0",
    )
    .bind(ref_date)
    .fetch_all(pool)
    .await
    .unwrap();
}

async fn explain(pool: &PgPool, label: &str, sql: &str) {
    let rows = sqlx::query(&format!("EXPLAIN (ANALYZE, BUFFERS) {sql}"))
        .fetch_all(pool)
        .await
        .expect("EXPLAIN ANALYZE failed");
    println!("\n--- EXPLAIN ANALYZE: {label} ---");
    for r in rows {
        let line: String = r.get(0);
        println!("{line}");
    }
}

async fn avg_http_ms(app: &axum::Router, cookie: &str, uri: &str) -> f64 {
    let start = Instant::now();
    for _ in 0..ITERS {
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
        assert_eq!(resp.status(), StatusCode::OK);
    }
    start.elapsed().as_secs_f64() * 1000.0 / ITERS as f64
}

#[tokio::test]
#[ignore]
async fn benchmark_explain_and_latency() {
    let admin = PgPoolOptions::new()
        .max_connections(2)
        .connect(TEST_DB_URL)
        .await
        .unwrap();
    sqlx::query("CREATE EXTENSION IF NOT EXISTS pg_trgm")
        .execute(&admin)
        .await
        .unwrap();
    for s in [OPT_SCHEMA, LEGACY_SCHEMA] {
        sqlx::query(&format!("DROP SCHEMA IF EXISTS {s} CASCADE"))
            .execute(&admin)
            .await
            .unwrap();
        sqlx::query(&format!("CREATE SCHEMA {s}"))
            .execute(&admin)
            .await
            .unwrap();
    }

    let opt_pool = connect_schema(OPT_SCHEMA).await;
    rdk_backend::run_migrations(&opt_pool).await.unwrap();
    seed_dummy_data(&opt_pool).await;

    let legacy_pool = connect_schema(LEGACY_SCHEMA).await;
    sqlx::raw_sql(
        r#"
        CREATE TABLE "user" (uid SERIAL PRIMARY KEY, email VARCHAR(120), username VARCHAR(80) UNIQUE NOT NULL, password TEXT NOT NULL, role VARCHAR(10) NOT NULL);
        CREATE TABLE family (id SERIAL PRIMARY KEY, kk CHAR(16) UNIQUE NOT NULL, address VARCHAR(200), rt VARCHAR(5), rw VARCHAR(5), kb VARCHAR(30), status_hamil BOOLEAN DEFAULT FALSE, disability BOOLEAN DEFAULT FALSE, putus_sekolah BOOLEAN DEFAULT FALSE);
        CREATE TABLE person (id SERIAL PRIMARY KEY, name VARCHAR(100), nik CHAR(16) UNIQUE NOT NULL, dob DATE, gender VARCHAR(15), disability VARCHAR(30), pendidikan VARCHAR(50), family_id CHAR(16) REFERENCES family(kk), status VARCHAR(20), menikah VARCHAR(20), pekerjaan VARCHAR(50));
        "#,
    )
    .execute(&legacy_pool)
    .await
    .unwrap();
    seed_dummy_data(&legacy_pool).await;

    // Seed admin user & session on optimized schema
    let pw_hash = hash_password("bench123".to_string()).await.unwrap();
    sqlx::query(r#"INSERT INTO "user" (username, password, role) VALUES ('bench_admin', $1, 'admin')"#)
        .bind(&pw_hash)
        .execute(&opt_pool)
        .await
        .unwrap();

    let redis = RedisCache::connect(Some(TEST_REDIS_URL)).await;
    let opt_app = rdk_backend::build_router(rdk_backend::build_state(
        AppConfig {
            cookie_secure: false,
            ..AppConfig::default()
        },
        opt_pool.clone(),
        redis.clone(),
    ));
    let cold_app = rdk_backend::build_router(rdk_backend::build_state(
        AppConfig {
            cookie_secure: false,
            ..AppConfig::default()
        },
        opt_pool.clone(),
        RedisCache::disabled(),
    ));

    let login_resp = opt_app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header(CONTENT_TYPE, "application/json")
                .extension(ConnectInfo(SocketAddr::new("10.10.0.1".parse::<IpAddr>().unwrap(), 12345)))
                .body(Body::from(
                    json!({ "username": "bench_admin", "password": "bench123", "remember_me": false })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let mut sess = String::new();
    for val in login_resp.headers().get_all(SET_COOKIE) {
        if let Some(v) = val.to_str().unwrap().split(';').next().unwrap().strip_prefix("rdk_session=") {
            sess = v.to_string();
        }
    }
    let cookie = format!("rdk_session={sess}");
    let ref_date = NaiveDate::from_ymd_opt(2026, 5, 10).unwrap();

    // EXPLAIN ANALYZE on indexed queries
    explain(
        &opt_pool,
        "PUS summary (EXISTS + idx_person_istri_dob)",
        "SELECT f.rw, COUNT(*) FROM family f WHERE EXISTS (SELECT 1 FROM person p WHERE p.family_id = f.kk AND p.status = 'Istri' AND p.dob <= DATE '2011-05-10' AND p.dob > DATE '1976-05-10') GROUP BY f.rw",
    )
    .await;
    explain(
        &opt_pool,
        "Remaja summary (EXISTS + idx_person_menikah_dob)",
        "SELECT f.rw, COUNT(*) FROM family f WHERE EXISTS (SELECT 1 FROM person p WHERE p.family_id = f.kk AND p.menikah = 'Belum Menikah' AND p.dob <= DATE '2016-05-10' AND p.dob > DATE '2001-05-10') GROUP BY f.rw",
    )
    .await;
    explain(
        &opt_pool,
        "Kelompok KB summary (GROUP BY kb)",
        "SELECT f.kb, COUNT(*) FROM family f GROUP BY f.kb",
    )
    .await;
    explain(
        &opt_pool,
        "WUS summary (idx_person_perempuan_dob)",
        "SELECT f.rw, COUNT(*) FROM person p JOIN family f ON f.kk = p.family_id WHERE p.gender = 'Perempuan' AND p.dob <= DATE '2011-05-10' AND p.dob > DATE '1976-05-10' GROUP BY f.rw",
    )
    .await;
    explain(
        &opt_pool,
        "ILIKE search on person.name (GIN trigram)",
        "SELECT f.id, f.kk FROM family f WHERE EXISTS (SELECT 1 FROM person ps WHERE ps.family_id = f.kk AND ps.name ILIKE '%Budi Keluarga 55%') LIMIT 10",
    )
    .await;
    explain(
        &opt_pool,
        "Session lookup (idx_user_sessions_token_hash_active)",
        "SELECT s.id, u.username FROM user_sessions s JOIN \"user\" u ON u.uid = s.user_id WHERE s.token_hash = E'\\\\x00' AND s.revoked_at IS NULL",
    )
    .await;

    let cases = [
        ("all-data", "/api/all-data?page=1&page_size=10"),
        ("pus", "/api/pus?page=1&page_size=10&reference_date=2026-05-10"),
        ("remaja", "/api/remaja?page=1&page_size=10&reference_date=2026-05-10"),
        ("kelompok-kb", "/api/kelompok-kb?page=1&page_size=10"),
        ("kelompok-usia-subur", "/api/kelompok-usia-subur?page=1&page_size=10&reference_date=2026-05-10"),
    ];

    println!("\n=== BENCHMARK (6,000 persons / 1,200 families, avg of {ITERS} runs) ===");
    println!("{:<22} | {:>12} | {:>12} | {:>12}", "Endpoint", "Before (ms)", "After PG (ms)", "After Redis (ms)");
    println!("{:-<22}-+-{:-<12}-+-{:-<12}-+-{:-<12}", "", "", "", "");

    for (name, uri) in cases {
        let t0 = Instant::now();
        for _ in 0..ITERS {
            match name {
                "all-data" => legacy_all_data(&legacy_pool).await,
                "pus" => {
                    legacy_age_family_report(
                        &legacy_pool,
                        ref_date,
                        "p.status = 'Istri' AND date_part('year', age($1, p.dob)) BETWEEN 15 AND 49",
                    )
                    .await
                }
                "remaja" => {
                    legacy_age_family_report(
                        &legacy_pool,
                        ref_date,
                        "p.menikah = 'Belum Menikah' AND date_part('year', age($1, p.dob)) BETWEEN 10 AND 24",
                    )
                    .await
                }
                "kelompok-kb" => legacy_kelompok_kb(&legacy_pool).await,
                "kelompok-usia-subur" => legacy_wus(&legacy_pool, ref_date).await,
                _ => unreachable!(),
            }
        }
        let before_ms = t0.elapsed().as_secs_f64() * 1000.0 / ITERS as f64;

        let after_pg_ms = avg_http_ms(&cold_app, &cookie, uri).await;

        // Warm cache once before measuring warm Redis latency
        let _ = avg_http_ms(&opt_app, &cookie, uri).await;
        let after_redis_ms = avg_http_ms(&opt_app, &cookie, uri).await;

        println!(
            "{:<22} | {:>12.2} | {:>12.2} | {:>12.2}",
            name, before_ms, after_pg_ms, after_redis_ms
        );
    }

    opt_pool.close().await;
    legacy_pool.close().await;
    for s in [OPT_SCHEMA, LEGACY_SCHEMA] {
        sqlx::query(&format!("DROP SCHEMA IF EXISTS {s} CASCADE"))
            .execute(&admin)
            .await
            .unwrap();
    }
    admin.close().await;
}
