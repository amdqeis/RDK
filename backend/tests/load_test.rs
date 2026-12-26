use std::net::SocketAddr;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::NaiveDate;
use rdk_backend::config::AppConfig;
use rdk_backend::repository::redis::RedisCache;
use rdk_backend::service::auth_service::hash_password;
use serde_json::{Value, json};
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Row};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Barrier, oneshot};

const TEST_DB_URL: &str = "postgresql://key@127.0.0.1:5432/rdk_test";
const TEST_REDIS_URL: &str = "redis://127.0.0.1:6379";
const LOAD_SCHEMA: &str = "rdk_load_test";
const TOTAL_FAMILIES: usize = 5_000;
const CHUNK_SIZE: usize = 1_000;
const CONCURRENT_USERS: usize = 12;
const READ_REQS_PER_USER: usize = 100;
const MIXED_READS_PER_USER: usize = 40;
const MIXED_WRITES_PER_USER: usize = 10;

const READ_ENDPOINTS: [&str; 14] = [
    "/api/all-data?page=1&page_size=10",
    "/api/pus?page=1&page_size=10&reference_date=2026-05-10",
    "/api/ibu-hamil?page=1&page_size=10",
    "/api/balita?page=1&page_size=10&reference_date=2026-05-10",
    "/api/remaja?page=1&page_size=10&reference_date=2026-05-10",
    "/api/lansia?page=1&page_size=10&reference_date=2026-05-10",
    "/api/kelompok-balita?page=1&page_size=10&reference_date=2026-05-10",
    "/api/kelompok-remaja?page=1&page_size=10&reference_date=2026-05-10",
    "/api/kelompok-usia-subur?page=1&page_size=10&reference_date=2026-05-10",
    "/api/kelompok-usia-lansia?page=1&page_size=10&reference_date=2026-05-10",
    "/api/kelompok-kb?page=1&page_size=10",
    "/api/keluarga-disabilitas?page=1&page_size=10",
    "/api/keluarga-putus-sekolah?page=1&page_size=10",
    "/api/all-data?page=1&page_size=10&search=Warga",
];

#[derive(Clone)]
struct UserSpec {
    idx: usize,
    username: String,
    role: String,
    write_rw: String,
}

#[derive(Clone)]
struct UserSession {
    spec: UserSpec,
    session_token: String,
    csrf_token: String,
}

struct HttpResponse {
    status: u16,
    set_cookies: Vec<String>,
    body: Vec<u8>,
}

struct KeepAliveClient {
    addr: SocketAddr,
    stream: Option<BufReader<TcpStream>>,
}

impl KeepAliveClient {
    fn new(addr: SocketAddr) -> Self {
        Self { addr, stream: None }
    }

    async fn ensure_connected(&mut self) -> Result<&mut BufReader<TcpStream>, String> {
        if self.stream.is_none() {
            let stream = TcpStream::connect(self.addr)
                .await
                .map_err(|e| format!("tcp connect failed: {e}"))?;
            let _ = stream.set_nodelay(true);
            self.stream = Some(BufReader::new(stream));
        }
        Ok(self.stream.as_mut().expect("stream initialized"))
    }

    async fn request(
        &mut self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Option<&[u8]>,
    ) -> Result<HttpResponse, String> {
        for attempt in 0..2 {
            match self.send_once(method, path, headers, body).await {
                Ok(resp) => return Ok(resp),
                Err(err) => {
                    self.stream = None;
                    if attempt == 1 {
                        return Err(err);
                    }
                }
            }
        }
        unreachable!()
    }

    async fn send_once(
        &mut self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Option<&[u8]>,
    ) -> Result<HttpResponse, String> {
        let addr = self.addr;
        let reader = self.ensure_connected().await?;
        let mut req = format!("{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: keep-alive\r\n");
        for (k, v) in headers {
            req.push_str(&format!("{k}: {v}\r\n"));
        }
        let payload = body.unwrap_or(&[]);
        if !payload.is_empty() {
            req.push_str(&format!("Content-Length: {}\r\n", payload.len()));
        }
        req.push_str("\r\n");

        reader
            .get_mut()
            .write_all(req.as_bytes())
            .await
            .map_err(|e| format!("write header failed: {e}"))?;
        if !payload.is_empty() {
            reader
                .get_mut()
                .write_all(payload)
                .await
                .map_err(|e| format!("write body failed: {e}"))?;
        }
        reader
            .get_mut()
            .flush()
            .await
            .map_err(|e| format!("flush failed: {e}"))?;

        let mut status_line = String::new();
        let n = reader
            .read_line(&mut status_line)
            .await
            .map_err(|e| format!("read status failed: {e}"))?;
        if n == 0 {
            return Err("connection closed by peer".to_string());
        }
        let status: u16 = status_line
            .split_whitespace()
            .nth(1)
            .ok_or_else(|| format!("invalid status line: {status_line:?}"))?
            .parse()
            .map_err(|e| format!("invalid status code: {e}"))?;

        let mut content_length: Option<usize> = None;
        let mut is_chunked = false;
        let mut close_conn = false;
        let mut set_cookies = Vec::new();

        loop {
            let mut line = String::new();
            let bytes = reader
                .read_line(&mut line)
                .await
                .map_err(|e| format!("read header failed: {e}"))?;
            if bytes == 0 {
                return Err("unexpected EOF in headers".to_string());
            }
            let trimmed = line.trim_end_matches(['\r', '\n']);
            if trimmed.is_empty() {
                break;
            }
            if let Some((name, val)) = trimmed.split_once(':') {
                let name_lc = name.trim().to_ascii_lowercase();
                let val_trimmed = val.trim();
                match name_lc.as_str() {
                    "content-length" => {
                        content_length = val_trimmed.parse::<usize>().ok();
                    }
                    "transfer-encoding" => {
                        if val_trimmed.to_ascii_lowercase().contains("chunked") {
                            is_chunked = true;
                        }
                    }
                    "connection" => {
                        if val_trimmed.eq_ignore_ascii_case("close") {
                            close_conn = true;
                        }
                    }
                    "set-cookie" => {
                        set_cookies.push(val_trimmed.to_string());
                    }
                    _ => {}
                }
            }
        }

        let resp_body = if status == 204 || status == 304 || method == "HEAD" {
            Vec::new()
        } else if is_chunked {
            read_chunked_body(reader).await?
        } else if let Some(len) = content_length {
            let mut buf = vec![0u8; len];
            reader
                .read_exact(&mut buf)
                .await
                .map_err(|e| format!("read body failed: {e}"))?;
            buf
        } else {
            Vec::new()
        };

        if close_conn {
            self.stream = None;
        }

        Ok(HttpResponse {
            status,
            set_cookies,
            body: resp_body,
        })
    }
}

async fn read_chunked_body(reader: &mut BufReader<TcpStream>) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    loop {
        let mut size_line = String::new();
        reader
            .read_line(&mut size_line)
            .await
            .map_err(|e| format!("read chunk size failed: {e}"))?;
        let hex_part = size_line.trim().split(';').next().unwrap_or("0");
        let chunk_len = usize::from_str_radix(hex_part, 16)
            .map_err(|e| format!("invalid chunk size '{hex_part}': {e}"))?;
        if chunk_len == 0 {
            let mut trailer = String::new();
            let _ = reader.read_line(&mut trailer).await;
            break;
        }
        let mut chunk = vec![0u8; chunk_len];
        reader
            .read_exact(&mut chunk)
            .await
            .map_err(|e| format!("read chunk data failed: {e}"))?;
        out.extend_from_slice(&chunk);
        let mut crlf = [0u8; 2];
        reader
            .read_exact(&mut crlf)
            .await
            .map_err(|e| format!("read chunk crlf failed: {e}"))?;
    }
    Ok(out)
}

fn extract_auth_cookies(set_cookies: &[String]) -> (String, String) {
    let mut sess = String::new();
    let mut csrf = String::new();
    for raw in set_cookies {
        let pair = raw.split(';').next().unwrap_or_default();
        if let Some(v) = pair.strip_prefix("rdk_session=") {
            sess = v.to_string();
        } else if let Some(v) = pair.strip_prefix("rdk_csrf=") {
            csrf = v.to_string();
        }
    }
    (sess, csrf)
}

struct Stats {
    count: usize,
    min_ms: f64,
    avg_ms: f64,
    p50_ms: f64,
    p95_ms: f64,
    p99_ms: f64,
    max_ms: f64,
}

fn compute_stats(samples: &[f64]) -> Stats {
    if samples.is_empty() {
        return Stats {
            count: 0,
            min_ms: 0.0,
            avg_ms: 0.0,
            p50_ms: 0.0,
            p95_ms: 0.0,
            p99_ms: 0.0,
            max_ms: 0.0,
        };
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let n = sorted.len();
    let sum: f64 = sorted.iter().sum();
    let pct = |p: f64| -> f64 {
        let idx = ((n as f64 - 1.0) * p).round() as usize;
        sorted[idx.min(n - 1)]
    };
    Stats {
        count: n,
        min_ms: sorted[0],
        avg_ms: sum / n as f64,
        p50_ms: pct(0.50),
        p95_ms: pct(0.95),
        p99_ms: pct(0.99),
        max_ms: sorted[n - 1],
    }
}

fn print_stats(label: &str, samples: &[f64], wall: Option<Duration>, errors: usize) {
    let s = compute_stats(samples);
    let rps = wall
        .map(|d| format!("{:.1}", s.count as f64 / d.as_secs_f64()))
        .unwrap_or_else(|| "-".to_string());
    let wall_ms = wall
        .map(|d| format!("{:.1}", d.as_secs_f64() * 1000.0))
        .unwrap_or_else(|| "-".to_string());
    println!(
        "{:<34} | {:>5} | {:>5} | {:>8} | {:>8} | {:>7.2} | {:>7.2} | {:>7.2} | {:>7.2} | {:>7.2} | {:>7.2}",
        label,
        s.count,
        errors,
        wall_ms,
        rps,
        s.min_ms,
        s.avg_ms,
        s.p50_ms,
        s.p95_ms,
        s.p99_ms,
        s.max_ms
    );
}

async fn connect_load_pool() -> PgPool {
    PgPoolOptions::new()
        .max_connections(20)
        .acquire_timeout(Duration::from_secs(10))
        .after_connect(|conn, _| {
            Box::pin(async move {
                sqlx::query(&format!("SET search_path TO {LOAD_SCHEMA}, public"))
                    .execute(conn)
                    .await?;
                Ok(())
            })
        })
        .connect(TEST_DB_URL)
        .await
        .expect("connect load pool")
}

async fn seed_5000_families(pool: &PgPool) -> (i64, i64) {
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
        "Tidak",
        "Disabilitas Netra",
        "Disabilitas Daksa",
    ];
    let pend_opts = ["Belum Sekolah", "SD", "SMP", "SMA", "S1", "Putus Sekolah"];

    let mut person_seq = 0u64;
    let mut tx = pool.begin().await.expect("begin seed tx");

    for chunk_start in (0..TOTAL_FAMILIES).step_by(CHUNK_SIZE) {
        let chunk_end = (chunk_start + CHUNK_SIZE).min(TOTAL_FAMILIES);
        let fam_count = chunk_end - chunk_start;

        let mut fam_kks = Vec::with_capacity(fam_count);
        let mut fam_addrs = Vec::with_capacity(fam_count);
        let mut fam_rts = Vec::with_capacity(fam_count);
        let mut fam_rws = Vec::with_capacity(fam_count);
        let mut fam_kbs = Vec::with_capacity(fam_count);
        let mut fam_hamil = Vec::with_capacity(fam_count);
        let mut fam_dis = Vec::with_capacity(fam_count);
        let mut fam_ps = Vec::with_capacity(fam_count);

        let mut p_fams = Vec::with_capacity(fam_count * 4);
        let mut p_names = Vec::with_capacity(fam_count * 4);
        let mut p_niks = Vec::with_capacity(fam_count * 4);
        let mut p_dobs = Vec::with_capacity(fam_count * 4);
        let mut p_genders = Vec::with_capacity(fam_count * 4);
        let mut p_dis = Vec::with_capacity(fam_count * 4);
        let mut p_pend = Vec::with_capacity(fam_count * 4);
        let mut p_status = Vec::with_capacity(fam_count * 4);
        let mut p_menikah = Vec::with_capacity(fam_count * 4);
        let mut p_job = Vec::with_capacity(fam_count * 4);

        for f_idx in chunk_start..chunk_end {
            let kk = format!("327301{:010}", f_idx + 1);
            let rw = format!("{:02}", (f_idx % 12) + 1);
            let rt = format!("{:02}", (f_idx % 10) + 1);
            let kb = kb_opts[f_idx % kb_opts.len()];
            let hamil = f_idx.is_multiple_of(15);
            let member_count = 3 + (f_idx % 3);
            let mut any_dis = false;
            let mut any_ps = false;

            for m_idx in 0..member_count {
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
                    0 => 1960 + (f_idx % 35) as i32,
                    1 => 1965 + (f_idx % 35) as i32,
                    2 => 2002 + (f_idx % 18) as i32,
                    3 => 2019 + (f_idx % 8) as i32,
                    _ => 1951 + (f_idx % 18) as i32,
                };
                let month = ((f_idx + m_idx) % 12) as u32 + 1;
                let day = ((f_idx * 3 + m_idx) % 28) as u32 + 1;
                let dob = NaiveDate::from_ymd_opt(birth_year, month, day).expect("valid dob");
                let dis = dis_opts[(f_idx + m_idx) % dis_opts.len()];
                let pend = pend_opts[(f_idx + m_idx * 2) % pend_opts.len()];
                if dis != "Tidak" {
                    any_dis = true;
                }
                if pend == "Putus Sekolah" {
                    any_ps = true;
                }
                let menikah = if m_idx <= 1 || (m_idx == 2 && f_idx.is_multiple_of(6)) {
                    "Menikah"
                } else {
                    "Belum Menikah"
                };
                let name = match m_idx {
                    0 => format!("Budi Kepala {f_idx}"),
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
            fam_addrs.push(format!("Jl. Cipamokolan No. {f_idx}"));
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
        .expect("insert families chunk");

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
        .expect("insert persons chunk");
    }

    tx.commit().await.expect("commit seed tx");
    sqlx::query("ANALYZE family").execute(pool).await.unwrap();
    sqlx::query("ANALYZE person").execute(pool).await.unwrap();

    let fam_total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM family")
        .fetch_one(pool)
        .await
        .unwrap();
    let per_total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM person")
        .fetch_one(pool)
        .await
        .unwrap();
    (fam_total, per_total)
}

async fn seed_users(pool: &PgPool) -> Vec<UserSpec> {
    let pw_hash = hash_password("loadpass123".to_string())
        .await
        .expect("hash load password");
    let mut specs = Vec::with_capacity(CONCURRENT_USERS);
    for rw in 1..=10 {
        let rw_str = format!("{rw:02}");
        specs.push(UserSpec {
            idx: rw - 1,
            username: format!("load_rw{rw_str}"),
            role: rw_str.clone(),
            write_rw: rw_str,
        });
    }
    specs.push(UserSpec {
        idx: 10,
        username: "load_admin".to_string(),
        role: "admin".to_string(),
        write_rw: "11".to_string(),
    });
    specs.push(UserSpec {
        idx: 11,
        username: "load_superadmin".to_string(),
        role: "superadmin".to_string(),
        write_rw: "12".to_string(),
    });

    for spec in &specs {
        sqlx::query(
            r#"INSERT INTO "user" (username, password, role) VALUES ($1, $2, $3)"#,
        )
        .bind(&spec.username)
        .bind(&pw_hash)
        .bind(&spec.role)
        .execute(pool)
        .await
        .expect("insert load user");
    }
    sqlx::query(r#"ANALYZE "user""#).execute(pool).await.unwrap();
    sqlx::query("ANALYZE user_sessions").execute(pool).await.unwrap();
    specs
}

async fn spawn_server(
    pool: PgPool,
    redis: RedisCache,
) -> (SocketAddr, oneshot::Sender<()>, tokio::task::JoinHandle<()>) {
    let config = AppConfig {
        database_url: TEST_DB_URL.to_string(),
        redis_url: None,
        cookie_secure: false,
        cors_origin: Some("http://localhost:5173".to_string()),
        login_rate_limit_max: 100,
        login_rate_limit_ip_max: 500,
        ..AppConfig::default()
    };
    let app = rdk_backend::build_router(rdk_backend::build_state(config, pool, redis));
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind loopback");
    let addr = listener.local_addr().expect("local addr");
    let (tx, rx) = oneshot::channel::<()>();
    let handle = tokio::spawn(async move {
        let _ = axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
            .with_graceful_shutdown(async move {
                let _ = rx.await;
            })
            .await;
    });
    (addr, tx, handle)
}

async fn run_phase_login(addr: SocketAddr, specs: &[UserSpec]) -> (Vec<UserSession>, Vec<f64>, Duration, usize) {
    let barrier = Arc::new(Barrier::new(CONCURRENT_USERS));
    let mut tasks = Vec::with_capacity(CONCURRENT_USERS);
    let wall_start = Instant::now();

    for spec in specs.iter().cloned() {
        let b = barrier.clone();
        tasks.push(tokio::spawn(async move {
            let mut client = KeepAliveClient::new(addr);
            let payload = json!({
                "username": spec.username,
                "password": "loadpass123",
                "remember_me": false
            })
            .to_string();
            let ip = format!("10.20.0.{}", spec.idx + 1);
            b.wait().await;
            let t0 = Instant::now();
            let res = client
                .request(
                    "POST",
                    "/api/auth/login",
                    &[
                        ("Content-Type", "application/json"),
                        ("X-Forwarded-For", &ip),
                    ],
                    Some(payload.as_bytes()),
                )
                .await;
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            match res {
                Ok(resp) if resp.status == 200 => {
                    let (sess, csrf) = extract_auth_cookies(&resp.set_cookies);
                    (
                        Some(UserSession {
                            spec,
                            session_token: sess,
                            csrf_token: csrf,
                        }),
                        ms,
                        0usize,
                    )
                }
                Ok(resp) => {
                    eprintln!("login failed for {}: status {}", spec.username, resp.status);
                    (None, ms, 1usize)
                }
                Err(err) => {
                    eprintln!("login error for {}: {err}", spec.username);
                    (None, ms, 1usize)
                }
            }
        }));
    }

    let mut sessions = Vec::with_capacity(CONCURRENT_USERS);
    let mut samples = Vec::with_capacity(CONCURRENT_USERS);
    let mut errors = 0usize;
    for t in tasks {
        let (sess, ms, err) = t.await.expect("join login task");
        if let Some(s) = sess {
            sessions.push(s);
        }
        samples.push(ms);
        errors += err;
    }
    let wall = wall_start.elapsed();
    sessions.sort_by_key(|s| s.spec.idx);
    (sessions, samples, wall, errors)
}

async fn run_phase_reads(
    addr: SocketAddr,
    sessions: &[UserSession],
    warmup_first: bool,
) -> (Vec<f64>, Vec<f64>, Vec<f64>, Duration, usize) {
    if warmup_first {
        let mut client = KeepAliveClient::new(addr);
        for s in sessions {
            let cookie = format!("rdk_session={}; rdk_csrf={}", s.session_token, s.csrf_token);
            for path in READ_ENDPOINTS {
                let resp = client
                    .request("GET", path, &[("Cookie", &cookie)], None)
                    .await
                    .expect("warmup request");
                assert_eq!(resp.status, 200, "warmup failed on {path}");
            }
        }
    }

    let barrier = Arc::new(Barrier::new(CONCURRENT_USERS));
    let mut tasks = Vec::with_capacity(CONCURRENT_USERS);
    let wall_start = Instant::now();

    for sess in sessions.iter().cloned() {
        let b = barrier.clone();
        let is_admin = sess.spec.role == "admin" || sess.spec.role == "superadmin";
        tasks.push(tokio::spawn(async move {
            let mut client = KeepAliveClient::new(addr);
            let cookie = format!("rdk_session={}; rdk_csrf={}", sess.session_token, sess.csrf_token);
            let _ = client.ensure_connected().await;
            b.wait().await;

            let mut local_all = Vec::with_capacity(READ_REQS_PER_USER);
            let mut errors = 0usize;
            for i in 0..READ_REQS_PER_USER {
                let path = READ_ENDPOINTS[(sess.spec.idx + i) % READ_ENDPOINTS.len()];
                let t0 = Instant::now();
                let res = client
                    .request("GET", path, &[("Cookie", &cookie)], None)
                    .await;
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                local_all.push(ms);
                match res {
                    Ok(resp) if resp.status == 200 => {}
                    Ok(resp) => {
                        eprintln!("read failed {} {path}: {}", sess.spec.username, resp.status);
                        errors += 1;
                    }
                    Err(err) => {
                        eprintln!("read err {} {path}: {err}", sess.spec.username);
                        errors += 1;
                    }
                }
            }
            (is_admin, local_all, errors)
        }));
    }

    let mut all_samples = Vec::with_capacity(CONCURRENT_USERS * READ_REQS_PER_USER);
    let mut rw_samples = Vec::new();
    let mut admin_samples = Vec::new();
    let mut errors = 0usize;

    for t in tasks {
        let (is_admin, local, err) = t.await.expect("join read task");
        if is_admin {
            admin_samples.extend_from_slice(&local);
        } else {
            rw_samples.extend_from_slice(&local);
        }
        all_samples.extend(local);
        errors += err;
    }

    (all_samples, rw_samples, admin_samples, wall_start.elapsed(), errors)
}

async fn run_phase_mixed(
    addr: SocketAddr,
    sessions: &[UserSession],
) -> (Vec<f64>, Vec<f64>, Duration, usize, usize) {
    let barrier = Arc::new(Barrier::new(CONCURRENT_USERS));
    let mut tasks = Vec::with_capacity(CONCURRENT_USERS);
    let wall_start = Instant::now();

    for sess in sessions.iter().cloned() {
        let b = barrier.clone();
        tasks.push(tokio::spawn(async move {
            let mut client = KeepAliveClient::new(addr);
            let cookie = format!("rdk_session={}; rdk_csrf={}", sess.session_token, sess.csrf_token);
            let _ = client.ensure_connected().await;
            b.wait().await;

            let mut read_ms = Vec::with_capacity(MIXED_READS_PER_USER + MIXED_WRITES_PER_USER);
            let mut write_ms = Vec::with_capacity(MIXED_WRITES_PER_USER * 3);
            let mut errors = 0usize;

            let mut read_idx = 0usize;
            for iter in 0..MIXED_WRITES_PER_USER {
                for _ in 0..(MIXED_READS_PER_USER / MIXED_WRITES_PER_USER) {
                    let path = READ_ENDPOINTS[(sess.spec.idx + read_idx) % READ_ENDPOINTS.len()];
                    read_idx += 1;
                    let t0 = Instant::now();
                    let res = client
                        .request("GET", path, &[("Cookie", &cookie)], None)
                        .await;
                    read_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
                    if !matches!(res, Ok(r) if r.status == 200) {
                        errors += 1;
                    }
                }

                let kk = format!("327399{:02}{iter:04}0001", sess.spec.idx);
                let nik1 = format!("327399{:02}{iter:04}1001", sess.spec.idx);
                let nik2 = format!("327399{:02}{iter:04}1002", sess.spec.idx);
                let create_body = json!({
                    "kk": kk,
                    "rw": sess.spec.write_rw,
                    "rt": "01",
                    "address": "Jl. Uji Beban",
                    "kb": "Pil",
                    "status_hamil": false,
                    "kepala": {
                        "name": format!("Uji Kepala {} {iter}", sess.spec.idx),
                        "nik": nik1,
                        "dob": "1990-01-01",
                        "gender": "Laki-laki",
                        "disability": "Tidak",
                        "pendidikan": "SMA",
                        "menikah": "Menikah",
                        "pekerjaan": "Wiraswasta"
                    },
                    "istri": {
                        "name": format!("Uji Istri {} {iter}", sess.spec.idx),
                        "nik": nik2,
                        "dob": "1994-03-15",
                        "gender": "Perempuan",
                        "disability": "Tidak",
                        "pendidikan": "SMA",
                        "menikah": "Menikah",
                        "pekerjaan": "Mengurus rumah tangga"
                    }
                })
                .to_string();

                let t_create = Instant::now();
                let create_res = client
                    .request(
                        "POST",
                        "/api/families",
                        &[
                            ("Cookie", &cookie),
                            ("X-CSRF-Token", &sess.csrf_token),
                            ("Content-Type", "application/json"),
                        ],
                        Some(create_body.as_bytes()),
                    )
                    .await;
                write_ms.push(t_create.elapsed().as_secs_f64() * 1000.0);

                let fam_id = match create_res {
                    Ok(resp) if resp.status == 201 => {
                        let v: Value = serde_json::from_slice(&resp.body).unwrap_or(Value::Null);
                        v["family"]["id"].as_i64()
                    }
                    Ok(resp) => {
                        eprintln!(
                            "create failed {} iter {iter}: {} {}",
                            sess.spec.username,
                            resp.status,
                            String::from_utf8_lossy(&resp.body)
                        );
                        errors += 1;
                        None
                    }
                    Err(err) => {
                        eprintln!("create err {} iter {iter}: {err}", sess.spec.username);
                        errors += 1;
                        None
                    }
                };

                if let Some(id) = fam_id {
                    let upd_body = json!({
                        "rt": "02",
                        "address": "Jl. Uji Beban Update",
                        "kb": "Suntik",
                        "status_hamil": true
                    })
                    .to_string();
                    let t_upd = Instant::now();
                    let upd_res = client
                        .request(
                            "PUT",
                            &format!("/api/families/{id}"),
                            &[
                                ("Cookie", &cookie),
                                ("X-CSRF-Token", &sess.csrf_token),
                                ("Content-Type", "application/json"),
                            ],
                            Some(upd_body.as_bytes()),
                        )
                        .await;
                    write_ms.push(t_upd.elapsed().as_secs_f64() * 1000.0);
                    if !matches!(upd_res, Ok(r) if r.status == 200) {
                        errors += 1;
                    }

                    let t_verify = Instant::now();
                    let verify_res = client
                        .request(
                            "GET",
                            &format!("/api/all-data?page=1&page_size=10&search={kk}"),
                            &[("Cookie", &cookie)],
                            None,
                        )
                        .await;
                    read_ms.push(t_verify.elapsed().as_secs_f64() * 1000.0);
                    match verify_res {
                        Ok(resp) if resp.status == 200 => {
                            let v: Value = serde_json::from_slice(&resp.body).unwrap_or(Value::Null);
                            if v["filtered_total"].as_i64() != Some(1) {
                                eprintln!("verify mismatch for {kk}: {v}");
                                errors += 1;
                            }
                        }
                        _ => {
                            errors += 1;
                        }
                    }

                    let t_del = Instant::now();
                    let del_res = client
                        .request(
                            "DELETE",
                            &format!("/api/families/{id}"),
                            &[("Cookie", &cookie), ("X-CSRF-Token", &sess.csrf_token)],
                            None,
                        )
                        .await;
                    write_ms.push(t_del.elapsed().as_secs_f64() * 1000.0);
                    if !matches!(del_res, Ok(r) if r.status == 204) {
                        errors += 1;
                    }
                }
            }

            (read_ms, write_ms, errors)
        }));
    }

    let mut all_reads = Vec::new();
    let mut all_writes = Vec::new();
    let mut errors = 0usize;
    for t in tasks {
        let (r, w, e) = t.await.expect("join mixed task");
        all_reads.extend(r);
        all_writes.extend(w);
        errors += e;
    }
    let total_reqs = all_reads.len() + all_writes.len();
    (all_reads, all_writes, wall_start.elapsed(), total_reqs, errors)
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

async fn run_ab(label: &'static str, url: String, session_token: String) {
    let out = tokio::task::spawn_blocking(move || {
        let cookie_arg = format!("rdk_session={session_token}");
        Command::new("ab")
            .args(["-k", "-c", "12", "-n", "1200", "-C", &cookie_arg, &url])
            .output()
    })
    .await
    .expect("join ab task");
    println!("\n--- ApacheBench: {label} ---");
    match out {
        Ok(res) => {
            let stdout = String::from_utf8_lossy(&res.stdout);
            for line in stdout.lines() {
                if line.starts_with("Concurrency Level:")
                    || line.starts_with("Time taken for tests:")
                    || line.starts_with("Complete requests:")
                    || line.starts_with("Failed requests:")
                    || line.starts_with("Requests per second:")
                    || line.starts_with("Time per request:")
                    || line.contains("50%")
                    || line.contains("95%")
                    || line.contains("99%")
                    || line.contains("100%")
                {
                    println!("{line}");
                }
            }
            if !res.status.success() {
                eprintln!("ab stderr: {}", String::from_utf8_lossy(&res.stderr));
            }
        }
        Err(err) => println!("ab unavailable: {err}"),
    }
}

async fn execute_load_test() {
    let admin_pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(TEST_DB_URL)
        .await
        .expect("connect admin pg");
    sqlx::query("CREATE EXTENSION IF NOT EXISTS pg_trgm")
        .execute(&admin_pool)
        .await
        .expect("ensure pg_trgm");
    let pg_max_conn: String = sqlx::query_scalar("SHOW max_connections")
        .fetch_one(&admin_pool)
        .await
        .unwrap();
    let pg_ver: String = sqlx::query_scalar("SHOW server_version")
        .fetch_one(&admin_pool)
        .await
        .unwrap();
    sqlx::query(&format!("DROP SCHEMA IF EXISTS {LOAD_SCHEMA} CASCADE"))
        .execute(&admin_pool)
        .await
        .expect("drop old load schema");
    sqlx::query(&format!("CREATE SCHEMA {LOAD_SCHEMA}"))
        .execute(&admin_pool)
        .await
        .expect("create load schema");

    let pool = connect_load_pool().await;
    rdk_backend::run_migrations(&pool)
        .await
        .expect("run migrations on load schema");

    let seed_start = Instant::now();
    let (fam_count, person_count) = seed_5000_families(&pool).await;
    let user_specs = seed_users(&pool).await;
    let seed_ms = seed_start.elapsed().as_secs_f64() * 1000.0;

    explain(
        &pool,
        "all-data exact 16-digit KK search (decorrelated IN UNION)",
        "WITH page AS (SELECT f.id, f.kk, f.rt, f.rw, f.kb, f.status_hamil FROM family f WHERE EXISTS (SELECT 1 FROM person p WHERE p.family_id = f.kk) AND f.kk IN (SELECT f2.kk FROM family f2 WHERE f2.kk = '3273010000002500' UNION SELECT ps.family_id FROM person ps WHERE ps.name ILIKE '%3273010000002500%') ORDER BY f.kk ASC, f.id ASC LIMIT 10 OFFSET 0) SELECT page.id, page.kk, COALESCE(h.name, 'Tidak ditemukan') AS head FROM page LEFT JOIN LATERAL (SELECT p.name FROM person p WHERE p.family_id = page.kk AND p.status = 'Kepala Keluarga' ORDER BY p.id LIMIT 1) h ON TRUE ORDER BY page.kk ASC, page.id ASC",
    )
    .await;
    explain(
        &pool,
        "all-data name search '%Warga 1500%' (decorrelated IN UNION)",
        "WITH page AS (SELECT f.id, f.kk, f.rt, f.rw, f.kb, f.status_hamil FROM family f WHERE EXISTS (SELECT 1 FROM person p WHERE p.family_id = f.kk) AND f.kk IN (SELECT f2.kk FROM family f2 WHERE f2.kk::text ILIKE '%Warga 1500%' UNION SELECT ps.family_id FROM person ps WHERE ps.name ILIKE '%Warga 1500%') ORDER BY f.kk ASC, f.id ASC LIMIT 10 OFFSET 0) SELECT page.id, page.kk, COALESCE(h.name, 'Tidak ditemukan') AS head FROM page LEFT JOIN LATERAL (SELECT p.name FROM person p WHERE p.family_id = page.kk AND p.status = 'Kepala Keluarga' ORDER BY p.id LIMIT 1) h ON TRUE ORDER BY page.kk ASC, page.id ASC",
    )
    .await;
    explain(
        &pool,
        "all-data broad search '%Warga%' (decorrelated IN UNION)",
        "WITH page AS (SELECT f.id, f.kk, f.rt, f.rw, f.kb, f.status_hamil FROM family f WHERE EXISTS (SELECT 1 FROM person p WHERE p.family_id = f.kk) AND f.kk IN (SELECT f2.kk FROM family f2 WHERE f2.kk::text ILIKE '%Warga%' OR f2.rt ILIKE '%Warga%' OR f2.rw ILIKE '%Warga%' UNION SELECT ps.family_id FROM person ps WHERE ps.name ILIKE '%Warga%') ORDER BY f.kk ASC, f.id ASC LIMIT 10 OFFSET 0) SELECT page.id, page.kk, COALESCE(h.name, 'Tidak ditemukan') AS head FROM page LEFT JOIN LATERAL (SELECT p.name FROM person p WHERE p.family_id = page.kk AND p.status = 'Kepala Keluarga' ORDER BY p.id LIMIT 1) h ON TRUE ORDER BY page.kk ASC, page.id ASC",
    )
    .await;

    let redis = RedisCache::connect(Some(TEST_REDIS_URL)).await;
    assert!(redis.ping().await, "Redis test container must respond PONG");

    println!(
        "\n=== LOAD TEST ENVIRONMENT ===\nPostgreSQL: {pg_ver} (max_connections={pg_max_conn}, pool_max=20)\nDataset: {fam_count} families, {person_count} persons (RW 01-12), seeded in {seed_ms:.1} ms\nConcurrent users: 12 (10 RW officers + 1 admin + 1 superadmin)"
    );
    println!(
        "\n{:<34} | {:>5} | {:>5} | {:>8} | {:>8} | {:>7} | {:>7} | {:>7} | {:>7} | {:>7} | {:>7}",
        "Phase", "Reqs", "Errs", "Wall ms", "Req/s", "Min ms", "Avg ms", "P50 ms", "P95 ms", "P99 ms", "Max ms"
    );
    println!("{:-<129}", "");

    // Phase 0 + Phase 1: PostgreSQL only (Redis disabled)
    let (pg_addr, pg_stop, pg_handle) = spawn_server(pool.clone(), RedisCache::disabled()).await;
    let (pg_sessions, login_samples, login_wall, login_errs) =
        run_phase_login(pg_addr, &user_specs).await;
    assert_eq!(login_errs, 0, "Phase 0 login errors");
    assert_eq!(pg_sessions.len(), CONCURRENT_USERS);
    print_stats("Phase 0: 12 concurrent logins", &login_samples, Some(login_wall), login_errs);

    let (pg_all, pg_rw, pg_admin, pg_wall, pg_errs) =
        run_phase_reads(pg_addr, &pg_sessions, false).await;
    print_stats("Phase 1: PG-only reads (all)", &pg_all, Some(pg_wall), pg_errs);
    print_stats("  - RW officers (10 users)", &pg_rw, None, 0);
    print_stats("  - Admin/Superadmin (2 users)", &pg_admin, None, 0);
    assert_eq!(pg_errs, 0, "Phase 1 PG-only read errors");
    let _ = pg_stop.send(());
    let _ = pg_handle.await;

    // Phase 2 + Phase 3: PostgreSQL + Redis
    let (rd_addr, rd_stop, rd_handle) = spawn_server(pool.clone(), redis.clone()).await;
    let (rd_sessions, _, _, rd_login_errs) = run_phase_login(rd_addr, &user_specs).await;
    assert_eq!(rd_login_errs, 0);

    let (rd_all, rd_rw, rd_admin, rd_wall, rd_errs) =
        run_phase_reads(rd_addr, &rd_sessions, true).await;
    print_stats("Phase 2: PG+Redis reads (all)", &rd_all, Some(rd_wall), rd_errs);
    print_stats("  - RW officers (10 users)", &rd_rw, None, 0);
    print_stats("  - Admin/Superadmin (2 users)", &rd_admin, None, 0);
    assert_eq!(rd_errs, 0, "Phase 2 PG+Redis read errors");

    let (mix_reads, mix_writes, mix_wall, mix_total, mix_errs) =
        run_phase_mixed(rd_addr, &rd_sessions).await;
    let mut mix_all = Vec::with_capacity(mix_total);
    mix_all.extend_from_slice(&mix_reads);
    mix_all.extend_from_slice(&mix_writes);
    print_stats("Phase 3: Mixed R+W (all HTTP)", &mix_all, Some(mix_wall), mix_errs);
    print_stats("  - Reads + verify", &mix_reads, None, 0);
    print_stats("  - Writes (POST/PUT/DELETE)", &mix_writes, None, 0);
    assert_eq!(mix_errs, 0, "Phase 3 mixed R+W errors");

    let final_fam_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM family")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        final_fam_count, fam_count,
        "database row count must return to {fam_count} after cleanup DELETEs"
    );

    // Cross-check with ApacheBench (12 concurrency, 1200 requests) using admin session
    let admin_sess = rd_sessions[10].session_token.clone();
    run_ab(
        "GET /api/pus?reference_date=2026-05-10 (PG+Redis)",
        format!("http://{rd_addr}/api/pus?page=1&page_size=10&reference_date=2026-05-10"),
        admin_sess.clone(),
    )
    .await;
    run_ab(
        "GET /api/all-data?page=1&page_size=10 (PG+Redis)",
        format!("http://{rd_addr}/api/all-data?page=1&page_size=10"),
        admin_sess,
    )
    .await;

    let _ = rd_stop.send(());
    let _ = rd_handle.await;

    pool.close().await;
    sqlx::query(&format!("DROP SCHEMA IF EXISTS {LOAD_SCHEMA} CASCADE"))
        .execute(&admin_pool)
        .await
        .expect("drop load schema");
    admin_pool.close().await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn load_test_12_users_5000_families() {
    execute_load_test().await;
}
