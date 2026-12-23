use std::process::Command;

use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, COOKIE, SET_COOKIE};
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use rdk_backend::config::AppConfig;
use rdk_backend::repository::redis::RedisCache;
use rdk_backend::service::auth_service::hash_password;
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use tokio::sync::OnceCell;
use tower::ServiceExt;

static INIT_DB: OnceCell<()> = OnceCell::const_new();
const TEST_DB_URL: &str = "postgresql://key@127.0.0.1:5432/rdk_test";
const TEST_REDIS_URL: &str = "redis://127.0.0.1:6389";

async fn setup_app() -> (axum::Router, PgPool) {
    let config = AppConfig {
        database_url: TEST_DB_URL.to_string(),
        redis_url: Some(TEST_REDIS_URL.to_string()),
        cookie_secure: false,
        template_dir: "../file".into(),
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
    let state = rdk_backend::build_state(config, pool.clone(), redis);
    (rdk_backend::build_router(state), pool)
}

async fn login_as(app: &axum::Router, pool: &PgPool, username: &str, role: &str) -> (String, String, i32) {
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
                .header("x-forwarded-for", format!("10.2.0.{}", uid % 200))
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
    (format!("rdk_session={sess}; rdk_csrf={csrf}"), csrf, uid)
}

async fn read_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

async fn cleanup_family_by_kk(pool: &PgPool, kk: &str) {
    sqlx::query("DELETE FROM family WHERE kk = $1")
        .bind(kk)
        .execute(pool)
        .await
        .unwrap();
}

#[allow(clippy::too_many_arguments)]
fn member_json(name: &str, nik: &str, dob: &str, gender: &str, disability: &str, pendidikan: &str, status: Option<&str>, menikah: &str, pekerjaan: &str) -> Value {
    let mut obj = json!({
        "name": name,
        "nik": nik,
        "dob": dob,
        "gender": gender,
        "disability": disability,
        "pendidikan": pendidikan,
        "menikah": menikah,
        "pekerjaan": pekerjaan
    });
    if let Some(s) = status {
        obj["status"] = json!(s);
    }
    obj
}

fn build_populated_xlsx(cells: &[(&str, &str)]) -> Vec<u8> {
    let mut py_dict = String::from("{");
    for (k, v) in cells {
        py_dict.push_str(&format!("{k:?}: {v:?},"));
    }
    py_dict.push('}');

    let script = format!(
        r#"
import io, sys, zipfile, xml.etree.ElementTree as ET
NS = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
ET.register_namespace("", NS)
updates = {py_dict}
with zipfile.ZipFile("../file/Form_Data_Keluarga_RW01.xlsx", "r") as zin:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as zout:
        for item in zin.infolist():
            data = zin.read(item.filename)
            if item.filename == "xl/worksheets/sheet1.xml":
                root = ET.fromstring(data)
                ns = "{{" + NS + "}}"
                sheet_data = root.find(ns + "sheetData")
                rows_by_num = {{int(r.attrib["r"]): r for r in sheet_data.findall(ns + "row")}}
                for ref, val in updates.items():
                    row_num = int("".join(ch for ch in ref if ch.isdigit()))
                    row_el = rows_by_num.get(row_num)
                    if row_el is None:
                        row_el = ET.SubElement(sheet_data, ns + "row", {{"r": str(row_num)}})
                        rows_by_num[row_num] = row_el
                    cell_el = None
                    for c in row_el.findall(ns + "c"):
                        if c.attrib.get("r") == ref:
                            cell_el = c
                            break
                    if cell_el is None:
                        cell_el = ET.SubElement(row_el, ns + "c", {{"r": ref}})
                    for child in list(cell_el):
                        cell_el.remove(child)
                    cell_el.attrib["t"] = "inlineStr"
                    is_el = ET.SubElement(cell_el, ns + "is")
                    t_el = ET.SubElement(is_el, ns + "t")
                    t_el.text = val
                data = ET.tostring(root, encoding="utf-8", xml_declaration=True)
            zout.writestr(item, data)
sys.stdout.buffer.write(buf.getvalue())
"#
    );

    let out = Command::new("python3")
        .arg("-c")
        .arg(&script)
        .output()
        .expect("run python3 xlsx builder");
    assert!(
        out.status.success(),
        "python3 failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

fn multipart_body(boundary: &str, filename: &str, bytes: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: application/vnd.openxmlformats-officedocument.spreadsheetml.sheet\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

#[tokio::test]
async fn manual_create_full_family_preserves_fields_and_updates_flags() {
    let (app, pool) = setup_app().await;
    let (cookie, csrf, uid) = login_as(&app, &pool, "fam_rw01", "01").await;
    let kk = "3273010101019001";
    cleanup_family_by_kk(&pool, kk).await;

    let mut extras = Vec::new();
    for idx in 0..10 {
        let nik = format!("32730101010191{idx:02}");
        let status = if idx == 0 { "Kakek" } else { "Anak" };
        extras.push(member_json(
            &format!("Anggota {idx}"),
            &nik,
            "2008-05-01",
            "perempuan",
            "Tidak",
            "SMA",
            Some(status),
            "Belum Menikah",
            "Belum bekerja",
        ));
    }

    let payload = json!({
        "kk": kk,
        "rw": "1",
        "rt": "2",
        "address": "Jl. Cipamokolan No. 1",
        "kb": "Iud",
        "status_hamil": false,
        "kepala": member_json("Budi Santoso", "3273010101019010", "1980-01-01", "laki-laki", "Tidak", "S1", None, "Menikah", "Wiraswasta"),
        "istri": member_json("Siti Aminah", "3273010101019011", "1985-06-15", "perempuan", "Tidak", "SMA", None, "Menikah", "Pedagang"),
        "members": extras
    });

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/families")
                .header(CONTENT_TYPE, "application/json")
                .header(COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::from(payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let created = read_json(resp).await;
    let fam_id = created["family"]["id"].as_i64().unwrap();
    assert_eq!(created["family"]["rw"], "01");
    assert_eq!(created["family"]["rt"], "02");
    assert_eq!(created["family"]["kb"], "IUD");
    assert_eq!(created["family"]["disability"], false);
    assert_eq!(created["family"]["putus_sekolah"], false);

    let members = created["members"].as_array().unwrap();
    assert_eq!(members.len(), 12);
    let istri = members.iter().find(|m| m["status"] == "Istri").unwrap();
    assert_eq!(istri["pekerjaan"], "Pedagang");
    assert_eq!(istri["gender"], "Perempuan");
    let kakek = members.iter().find(|m| m["name"] == "Anggota 0").unwrap();
    assert_eq!(kakek["status"], "Kakek");
    let kakek_id = kakek["id"].as_i64().unwrap();

    let upd_person = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri(format!("/api/persons/{kakek_id}"))
                .header(CONTENT_TYPE, "application/json")
                .header(COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::from(
                    json!({
                        "name": "Anggota 0",
                        "nik": "3273010101019100",
                        "dob": "2008-05-01",
                        "gender": "Perempuan",
                        "disability": "daksa",
                        "pendidikan": "Tidak Sekolah",
                        "status": "Kakek",
                        "menikah": "Menikah",
                        "pekerjaan": "Pedagang"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(upd_person.status(), StatusCode::OK);
    let upd_json = read_json(upd_person).await;
    assert_eq!(upd_json["menikah"], "Menikah");
    assert_eq!(upd_json["disability"], "Disabilitas Daksa");
    assert_eq!(upd_json["pendidikan"], "Putus Sekolah");

    let detail = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/families/{fam_id}"))
                .header(COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let detail_json = read_json(detail).await;
    assert_eq!(detail_json["family"]["disability"], true);
    assert_eq!(detail_json["family"]["putus_sekolah"], true);

    let del_person = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/persons/{kakek_id}"))
                .header(COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_person.status(), StatusCode::NO_CONTENT);

    let detail_after = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/families/{fam_id}"))
                .header(COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let detail_after_json = read_json(detail_after).await;
    assert_eq!(detail_after_json["family"]["disability"], false);
    assert_eq!(detail_after_json["family"]["putus_sekolah"], false);

    let del_fam = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/families/{fam_id}"))
                .header(COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_fam.status(), StatusCode::NO_CONTENT);

    let remaining: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM person WHERE family_id = $1")
        .bind(kk)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(remaining, 0);

    sqlx::query(r#"DELETE FROM "user" WHERE uid = $1"#)
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn rw_isolation_and_transaction_rollback_on_duplicate_nik() {
    let (app, pool) = setup_app().await;
    let (cookie_rw1, csrf_rw1, uid1) = login_as(&app, &pool, "iso_rw01", "01").await;
    let (cookie_rw2, csrf_rw2, uid2) = login_as(&app, &pool, "iso_rw02", "02").await;
    let (cookie_admin, csrf_admin, uid_a) = login_as(&app, &pool, "iso_admin", "admin").await;

    let kk1 = "3273010101019201";
    let kk2 = "3273010101019202";
    cleanup_family_by_kk(&pool, kk1).await;
    cleanup_family_by_kk(&pool, kk2).await;

    let create_rw2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/families")
                .header(CONTENT_TYPE, "application/json")
                .header(COOKIE, &cookie_rw1)
                .header("x-csrf-token", &csrf_rw1)
                .body(Body::from(
                    json!({
                        "kk": kk2, "rw": "02", "rt": "01", "address": "", "kb": "Pil", "status_hamil": false,
                        "kepala": member_json("Andi", "3273010101019210", "1990-01-01", "L", "Tidak", "SMA", None, "Menikah", "Pedagang")
                    }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_rw2.status(), StatusCode::FORBIDDEN);

    let ok_rw2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/families")
                .header(CONTENT_TYPE, "application/json")
                .header(COOKIE, &cookie_rw2)
                .header("x-csrf-token", &csrf_rw2)
                .body(Body::from(
                    json!({
                        "kk": kk2, "rw": "02", "rt": "01", "address": "", "kb": "Pil", "status_hamil": false,
                        "kepala": member_json("Andi", "3273010101019210", "1990-01-01", "L", "Tidak", "SMA", None, "Menikah", "Pedagang")
                    }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_rw2.status(), StatusCode::CREATED);
    let fam2_id = read_json(ok_rw2).await["family"]["id"].as_i64().unwrap();

    for (method, uri) in [
        ("GET", format!("/api/families/{fam2_id}")),
        ("DELETE", format!("/api/families/{fam2_id}")),
    ] {
        let mut builder = Request::builder().method(method).uri(uri).header(COOKIE, &cookie_rw1);
        if method == "DELETE" {
            builder = builder.header("x-csrf-token", &csrf_rw1);
        }
        let resp = app.clone().oneshot(builder.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    }

    let dup_nik_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/families")
                .header(CONTENT_TYPE, "application/json")
                .header(COOKIE, &cookie_admin)
                .header("x-csrf-token", &csrf_admin)
                .body(Body::from(
                    json!({
                        "kk": kk1, "rw": "01", "rt": "01", "address": "", "kb": "Tidak Menggunakan", "status_hamil": false,
                        "kepala": member_json("Rollback", "3273010101019210", "1990-01-01", "L", "Tidak", "SMA", None, "Menikah", "Pedagang")
                    }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dup_nik_resp.status(), StatusCode::CONFLICT);

    let orphan: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM family WHERE kk = $1")
        .bind(kk1)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(orphan, 0);

    let tpl_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/templates/Form_Data_Keluarga_RW01.xlsx")
                .header(COOKIE, &cookie_rw1)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tpl_ok.status(), StatusCode::OK);

    let tpl_forbidden = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/templates/Form_Data_Keluarga_RW02.xlsx")
                .header(COOKIE, &cookie_rw1)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tpl_forbidden.status(), StatusCode::FORBIDDEN);

    let tpl_admin_forbidden = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/templates/Form_Data_Keluarga_admin.xlsx")
                .header(COOKIE, &cookie_rw1)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tpl_admin_forbidden.status(), StatusCode::FORBIDDEN);

    let tpl_traversal = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/templates/..%2F.env")
                .header(COOKIE, &cookie_admin)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tpl_traversal.status(), StatusCode::NOT_FOUND);

    cleanup_family_by_kk(&pool, kk2).await;
    sqlx::query(r#"DELETE FROM "user" WHERE uid = ANY($1)"#)
        .bind(vec![uid1, uid2, uid_a])
        .execute(&pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn excel_import_preview_commit_and_validation() {
    let (app, pool) = setup_app().await;
    let (cookie, csrf, uid) = login_as(&app, &pool, "xls_rw01", "01").await;
    let kk = "3273010101019301";
    cleanup_family_by_kk(&pool, kk).await;

    let valid_xlsx = build_populated_xlsx(&[
        ("D2", "01"),
        ("D3", "3"),
        ("D4", "Jl. Mawar No. 5"),
        ("D5", kk),
        ("D6", "Suntik"),
        ("D7", "Ya"),
        ("D8", "Hendra"),
        ("D9", "3273010101019310"),
        ("D10", "1988-03-10"),
        ("D11", "L"),
        ("D12", "Tidak"),
        ("D13", "S1"),
        ("D14", "Menikah"),
        ("D15", "PNS/BUMN"),
        ("D16", "Rina"),
        ("D17", "3273010101019311"),
        ("D18", "1992-07-20"),
        ("D19", "P"),
        ("D20", "Tidak"),
        ("D21", "SMA"),
        ("D22", "Menikah"),
        ("D23", "Mengurus rumah tangga"),
    ]);

    let boundary = "----rdktestboundary";
    let dry_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/import/excel?dry_run=true")
                .header(CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
                .header(COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::from(multipart_body(boundary, "rw01.xlsx", &valid_xlsx)))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dry_resp.status(), StatusCode::OK);
    let dry_json = read_json(dry_resp).await;
    assert_eq!(dry_json["committed"], false);
    assert_eq!(dry_json["member_count"], 2);

    let count_before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM family WHERE kk = $1")
        .bind(kk)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count_before, 0);

    let commit_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/import/excel")
                .header(CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
                .header(COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::from(multipart_body(boundary, "rw01.xlsx", &valid_xlsx)))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(commit_resp.status(), StatusCode::CREATED);
    let commit_json = read_json(commit_resp).await;
    assert_eq!(commit_json["committed"], true);
    assert_eq!(commit_json["family"]["rt"], "03");
    assert_eq!(commit_json["family"]["status_hamil"], true);

    let partial_xlsx = build_populated_xlsx(&[
        ("D2", "01"),
        ("D3", "3"),
        ("D4", "Jl. Melati"),
        ("D5", "3273010101019309"),
        ("D6", "Pil"),
        ("D7", "Tidak"),
        ("D8", "Partial Head"),
    ]);
    let bad_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/import/excel")
                .header(CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
                .header(COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::from(multipart_body(boundary, "bad.xlsx", &partial_xlsx)))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_resp.status(), StatusCode::BAD_REQUEST);
    let bad_json = read_json(bad_resp).await;
    assert!(bad_json["message"].as_str().unwrap().contains("D9"));

    cleanup_family_by_kk(&pool, kk).await;
    sqlx::query(r#"DELETE FROM "user" WHERE uid = $1"#)
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn excel_import_handles_template_quirks_leading_zero_and_numeric_serial_dates() {
    let (app, pool) = setup_app().await;
    let (cookie, csrf, uid) = login_as(&app, &pool, "xls_quirk_rw01", "01").await;
    let kk = "0123456789012345";
    let nik = "0012345678901234";
    cleanup_family_by_kk(&pool, kk).await;

    let script = r#"
import io, sys, zipfile, xml.etree.ElementTree as ET
NS = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
ET.register_namespace("", NS)
str_updates = {
    "D3": "4",
    "D4": "Jl. Uji Templat",
    "D5": "0123456789012345",
    "D6": "lud",
    "D7": "Tidak",
    "D8": "Budi Templat",
    "D9": "0012345678901234",
    "D11": "Laki",
    "D12": "Tidak",
    "D13": "SMA",
    "D14": " Menikah",
    "D15": "Wiraswasta",
}
num_updates = {
    "D10": "32212",
}
with zipfile.ZipFile("../file/Form_Data_Keluarga_RW01.xlsx", "r") as zin:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as zout:
        for item in zin.infolist():
            data = zin.read(item.filename)
            if item.filename == "xl/worksheets/sheet1.xml":
                root = ET.fromstring(data)
                ns = "{" + NS + "}"
                sheet_data = root.find(ns + "sheetData")
                rows_by_num = {int(r.attrib["r"]): r for r in sheet_data.findall(ns + "row")}
                def get_cell(ref):
                    row_num = int("".join(ch for ch in ref if ch.isdigit()))
                    row_el = rows_by_num.get(row_num)
                    if row_el is None:
                        row_el = ET.SubElement(sheet_data, ns + "row", {"r": str(row_num)})
                        rows_by_num[row_num] = row_el
                    for c in row_el.findall(ns + "c"):
                        if c.attrib.get("r") == ref:
                            return c
                    return ET.SubElement(row_el, ns + "c", {"r": ref})
                for ref, val in str_updates.items():
                    c = get_cell(ref)
                    for child in list(c):
                        c.remove(child)
                    c.attrib["t"] = "inlineStr"
                    is_el = ET.SubElement(c, ns + "is")
                    t_el = ET.SubElement(is_el, ns + "t")
                    t_el.text = val
                for ref, val in num_updates.items():
                    c = get_cell(ref)
                    for child in list(c):
                        c.remove(child)
                    c.attrib.pop("t", None)
                    c.attrib["s"] = "3"
                    v_el = ET.SubElement(c, ns + "v")
                    v_el.text = val
                data = ET.tostring(root, encoding="utf-8", xml_declaration=True)
            zout.writestr(item, data)
sys.stdout.buffer.write(buf.getvalue())
"#;

    let out = Command::new("python3")
        .arg("-c")
        .arg(script)
        .output()
        .expect("run python3 quirk xlsx builder");
    assert!(
        out.status.success(),
        "python3 failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let boundary = "----rdkquirkboundary";
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/import/excel")
                .header(CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
                .header(COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::from(multipart_body(boundary, "quirk.xlsx", &out.stdout)))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let body = read_json(resp).await;
    assert_eq!(body["family"]["rw"], "01");
    assert_eq!(body["family"]["rt"], "04");
    assert_eq!(body["family"]["kk"], kk);
    assert_eq!(body["family"]["kb"], "IUD");
    assert_eq!(body["members"][0]["nik"], nik);
    assert_eq!(body["members"][0]["dob"], "1988-03-10");
    assert_eq!(body["members"][0]["gender"], "Laki-laki");
    assert_eq!(body["members"][0]["menikah"], "Menikah");

    let too_long_addr = "A".repeat(201);
    let long_xlsx = build_populated_xlsx(&[
        ("D2", "01"),
        ("D3", "1"),
        ("D4", &too_long_addr),
        ("D5", "0123456789012399"),
        ("D6", "Pil"),
        ("D7", "Tidak"),
        ("D8", "Uji Alamat"),
        ("D9", "0012345678901299"),
        ("D10", "1990-01-01"),
        ("D11", "L"),
        ("D12", "Tidak"),
        ("D13", "SMA"),
        ("D14", "Menikah"),
        ("D15", "Pedagang"),
    ]);
    let bad_addr = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/import/excel")
                .header(CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
                .header(COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::from(multipart_body(boundary, "long.xlsx", &long_xlsx)))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_addr.status(), StatusCode::BAD_REQUEST);
    let bad_json = read_json(bad_addr).await;
    assert!(bad_json["message"].as_str().unwrap().contains("D4"));

    cleanup_family_by_kk(&pool, kk).await;
    sqlx::query(r#"DELETE FROM "user" WHERE uid = $1"#)
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
}
