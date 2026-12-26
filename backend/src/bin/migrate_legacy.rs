use std::env;
use std::process::ExitCode;
use std::time::Duration;

use chrono::{NaiveDate, Utc};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

fn validate_schema_name(schema: &str) -> Result<&str, String> {
    if schema.is_empty()
        || !schema
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err(format!(
            "Nama schema tidak valid: '{schema}'. Gunakan huruf, angka, dan underscore saja."
        ));
    }
    Ok(schema)
}

async fn connect_pool(url: &str, schema: Option<&str>) -> Result<PgPool, String> {
    let schema_owned = schema.map(validate_schema_name).transpose()?.map(str::to_string);
    let mut opts = PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(10));
    if let Some(s) = schema_owned {
        opts = opts.after_connect(move |conn, _| {
            let s = s.clone();
            Box::pin(async move {
                sqlx::query(&format!("SET search_path TO \"{s}\", public"))
                    .execute(conn)
                    .await?;
                Ok(())
            })
        });
    }
    opts.connect(url)
        .await
        .map_err(|err| format!("Gagal terhubung ke PostgreSQL: {err}"))
}

fn print_usage() {
    eprintln!(
        "Penggunaan:\n  \
         migrate_legacy audit --source-url <PG_URL> [--source-schema <SCHEMA>]\n  \
         migrate_legacy migrate --source-url <PG_URL> --target-url <PG_URL> [--source-schema <SCHEMA>] [--target-schema <SCHEMA>] [--reference-date YYYY-MM-DD]\n  \
         migrate_legacy upgrade-in-place --database-url <PG_URL> [--schema <SCHEMA>] [--reference-date YYYY-MM-DD]\n  \
         migrate_legacy verify --source-url <PG_URL> --target-url <PG_URL> [--source-schema <SCHEMA>] [--target-schema <SCHEMA>] [--reference-date YYYY-MM-DD]"
    );
}

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help" | "help") {
        print_usage();
        return ExitCode::SUCCESS;
    }

    let command = args[0].as_str();
    let mut source_url: Option<String> = None;
    let mut target_url: Option<String> = None;
    let mut database_url: Option<String> = None;
    let mut source_schema: Option<String> = None;
    let mut target_schema: Option<String> = None;
    let mut schema: Option<String> = None;
    let mut reference_date: NaiveDate = Utc::now().date_naive();

    let mut i = 1;
    while i < args.len() {
        let flag = args[i].as_str();
        let value = args.get(i + 1).map(String::as_str);
        match (flag, value) {
            ("--source-url", Some(v)) => source_url = Some(v.to_string()),
            ("--target-url", Some(v)) => target_url = Some(v.to_string()),
            ("--database-url", Some(v)) => database_url = Some(v.to_string()),
            ("--source-schema", Some(v)) => source_schema = Some(v.to_string()),
            ("--target-schema", Some(v)) => target_schema = Some(v.to_string()),
            ("--schema", Some(v)) => schema = Some(v.to_string()),
            ("--reference-date", Some(v)) => match NaiveDate::parse_from_str(v, "%Y-%m-%d") {
                Ok(d) => reference_date = d,
                Err(_) => {
                    eprintln!("Format --reference-date tidak valid. Gunakan YYYY-MM-DD.");
                    return ExitCode::FAILURE;
                }
            },
            _ => {
                eprintln!("Argumen tidak dikenal atau kurang nilai: {flag}");
                print_usage();
                return ExitCode::FAILURE;
            }
        }
        i += 2;
    }

    if command == "upgrade-in-place" {
        let Some(db_url) = database_url else {
            eprintln!("--database-url wajib diisi untuk perintah upgrade-in-place.");
            print_usage();
            return ExitCode::FAILURE;
        };
        let pool = match connect_pool(&db_url, schema.as_deref()).await {
            Ok(p) => p,
            Err(err) => {
                eprintln!("{err}");
                return ExitCode::FAILURE;
            }
        };
        return match rdk_backend::migration::upgrade_legacy_database_in_place(
            &pool,
            reference_date,
        )
        .await
        {
            Ok(report) => {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).expect("serialize upgrade report")
                );
                if report.verification.passed {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                }
            }
            Err(err) => {
                eprintln!("Upgrade in-place gagal: {err}");
                ExitCode::FAILURE
            }
        };
    }

    let Some(src_url) = source_url else {
        eprintln!("--source-url wajib diisi.");
        print_usage();
        return ExitCode::FAILURE;
    };

    let src_pool = match connect_pool(&src_url, source_schema.as_deref()).await {
        Ok(p) => p,
        Err(err) => {
            eprintln!("{err}");
            return ExitCode::FAILURE;
        }
    };

    match command {
        "audit" => match rdk_backend::migration::audit_legacy_database(&src_pool).await {
            Ok(report) => {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).expect("serialize audit report")
                );
                if report.ready_to_migrate {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                }
            }
            Err(err) => {
                eprintln!("Audit gagal: {err}");
                ExitCode::FAILURE
            }
        },
        "migrate" => {
            let Some(dst_url) = target_url else {
                eprintln!("--target-url wajib diisi untuk perintah migrate.");
                print_usage();
                return ExitCode::FAILURE;
            };
            let dst_pool = match connect_pool(&dst_url, target_schema.as_deref()).await {
                Ok(p) => p,
                Err(err) => {
                    eprintln!("{err}");
                    return ExitCode::FAILURE;
                }
            };
            match rdk_backend::migration::migrate_legacy_database(
                &src_pool,
                &dst_pool,
                reference_date,
            )
            .await
            {
                Ok(report) => {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&report).expect("serialize execution report")
                    );
                    if report.verification.passed {
                        ExitCode::SUCCESS
                    } else {
                        ExitCode::FAILURE
                    }
                }
                Err(err) => {
                    eprintln!("Migrasi gagal: {err}");
                    ExitCode::FAILURE
                }
            }
        }
        "verify" => {
            let Some(dst_url) = target_url else {
                eprintln!("--target-url wajib diisi untuk perintah verify.");
                print_usage();
                return ExitCode::FAILURE;
            };
            let dst_pool = match connect_pool(&dst_url, target_schema.as_deref()).await {
                Ok(p) => p,
                Err(err) => {
                    eprintln!("{err}");
                    return ExitCode::FAILURE;
                }
            };
            match rdk_backend::migration::verify_migrated_database(
                &src_pool,
                &dst_pool,
                reference_date,
            )
            .await
            {
                Ok(report) => {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&report)
                            .expect("serialize verification report")
                    );
                    if report.passed {
                        ExitCode::SUCCESS
                    } else {
                        ExitCode::FAILURE
                    }
                }
                Err(err) => {
                    eprintln!("Verifikasi gagal: {err}");
                    ExitCode::FAILURE
                }
            }
        }
        other => {
            eprintln!("Perintah tidak dikenal: {other}");
            print_usage();
            ExitCode::FAILURE
        }
    }
}
