use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{Datelike, NaiveDate};
use serde::Serialize;
use sqlx::{PgPool, Postgres, Row, Transaction};

use crate::domain::auth::Role;
use crate::domain::enums::{
    KB_METHODS, KB_NONE, compute_family_flags, normalize_disability, normalize_gender,
    normalize_kb, normalize_menikah, normalize_pekerjaan, normalize_pendidikan, normalize_rt,
    normalize_rw, normalize_status_hubungan, validate_16_digits,
};
use crate::domain::report::{
    FamilyReportKind, NormalizedReportParams, PersonReportKind,
};
use crate::error::AppError;
use crate::repository::report_repo::ReportRepo;

const INSERT_CHUNK_SIZE: usize = 1_000;
const MAX_REPORTED_ERRORS: usize = 200;
const MAX_WARNING_SAMPLES: usize = 20;

const CANONICAL_DISABILITIES: [&str; 8] = [
    "Tidak",
    "Disabilitas Netra",
    "Disabilitas Rungu",
    "Disabilitas Wicara",
    "Disabilitas Daksa",
    "Disabilitas Intelektual",
    "Disabilitas Psikososial",
    "Disabilitas Ganda",
];

const CANONICAL_PENDIDIKAN: [&str; 9] = [
    "Belum Sekolah",
    "Putus Sekolah",
    "SD",
    "SMP",
    "SMA",
    "S1",
    "Diploma III",
    "S2",
    "S3",
];

const CANONICAL_STATUS_HUBUNGAN: [&str; 10] = [
    "Kepala Keluarga",
    "Istri",
    "Anak",
    "Ayah",
    "Ibu",
    "Kakek",
    "Nenek",
    "Keponakan",
    "Cucu",
    "Lainnya",
];

const CANONICAL_PEKERJAAN: [&str; 10] = [
    "Belum bekerja",
    "Buruh harian lepas",
    "Pedagang",
    "Wiraswasta",
    "Pegawai swasta/honorer",
    "PNS/BUMN",
    "TNI/Polri",
    "Pensiunan",
    "Pelaut",
    "Mengurus rumah tangga",
];

#[derive(Debug, Clone, Serialize)]
pub struct TableCounts {
    pub users: usize,
    pub families: usize,
    pub persons: usize,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct NormalizationFixes {
    pub user_role_normalized: usize,
    pub family_rw_normalized: usize,
    pub family_rt_normalized: usize,
    pub family_address_normalized: usize,
    pub family_kb_normalized: usize,
    pub family_status_hamil_defaulted: usize,
    pub recomputed_disability_fixes: usize,
    pub recomputed_putus_sekolah_fixes: usize,
    pub person_gender_normalized: usize,
    pub person_disability_normalized: usize,
    pub person_pendidikan_normalized: usize,
    pub person_status_normalized: usize,
    pub person_menikah_normalized: usize,
    pub person_pekerjaan_normalized: usize,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct StructuralWarnings {
    pub inactive_role_00_users: usize,
    pub empty_families: usize,
    pub empty_family_kk_samples: Vec<String>,
    pub headless_families: usize,
    pub headless_family_kk_samples: Vec<String>,
    pub duplicate_head_families: usize,
    pub duplicate_head_kk_samples: Vec<String>,
    pub duplicate_wife_families: usize,
    pub duplicate_wife_kk_samples: Vec<String>,
    pub over_capacity_families: usize,
    pub over_capacity_kk_samples: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BlockingError {
    pub table: &'static str,
    pub row_id: i32,
    pub field: &'static str,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MigrationAuditReport {
    pub ready_to_migrate: bool,
    pub source_counts: TableCounts,
    pub normalization_fixes: NormalizationFixes,
    pub structural_warnings: StructuralWarnings,
    pub total_blocking_errors: usize,
    pub blocking_errors: Vec<BlockingError>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReportReconciliation {
    pub report: &'static str,
    pub unit: &'static str,
    pub expected_total: i64,
    pub actual_total: i64,
    pub expected_filtered_total: i64,
    pub actual_filtered_total: i64,
    pub matched: bool,
    pub mismatch_detail: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SequenceStatus {
    pub table: &'static str,
    pub column: &'static str,
    pub max_id: Option<i64>,
    pub sequence_last_value: i64,
    pub is_called: bool,
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct VerificationChecks {
    pub row_counts_match: bool,
    pub pk_and_natural_keys_match: bool,
    pub zero_orphan_persons: bool,
    pub family_flags_consistent: bool,
    pub canonical_enums_only: bool,
    pub cascade_constraints_present: bool,
    pub sequences_synchronized: bool,
    pub all_13_reports_match: bool,
    pub dashboard_summary_matches: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MigrationVerificationReport {
    pub passed: bool,
    pub reference_date: NaiveDate,
    pub source_counts: TableCounts,
    pub target_counts: TableCounts,
    pub checks: VerificationChecks,
    pub diagnostics: Vec<String>,
    pub sequences: Vec<SequenceStatus>,
    pub reports: Vec<ReportReconciliation>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MigrationExecutionReport {
    pub migrated: bool,
    pub audit: MigrationAuditReport,
    pub verification: MigrationVerificationReport,
}

#[derive(Debug, Clone)]
struct CleanUser {
    uid: i32,
    email: Option<String>,
    username: String,
    password: String,
    role: String,
}

#[derive(Debug, Clone)]
struct CleanFamily {
    id: i32,
    kk: String,
    address: String,
    rt: String,
    rw: String,
    kb: String,
    status_hamil: bool,
    disability: bool,
    putus_sekolah: bool,
}

#[derive(Debug, Clone)]
struct CleanPerson {
    id: i32,
    family_id: String,
    name: String,
    nik: String,
    dob: NaiveDate,
    gender: String,
    disability: String,
    pendidikan: String,
    status: String,
    menikah: String,
    pekerjaan: String,
}

struct NormalizedDataset {
    users: Vec<CleanUser>,
    families: Vec<CleanFamily>,
    persons: Vec<CleanPerson>,
    audit: MigrationAuditReport,
}

pub async fn audit_legacy_database(source_pool: &PgPool) -> Result<MigrationAuditReport, AppError> {
    let mut tx = begin_readonly_tx(source_pool).await?;
    let dataset = load_and_normalize(&mut tx).await?;
    tx.rollback().await?;
    Ok(dataset.audit)
}

pub async fn migrate_legacy_database(
    source_pool: &PgPool,
    target_pool: &PgPool,
    reference_date: NaiveDate,
) -> Result<MigrationExecutionReport, AppError> {
    let mut source_tx = begin_readonly_tx(source_pool).await?;
    let dataset = load_and_normalize(&mut source_tx).await?;
    if !dataset.audit.ready_to_migrate {
        let _ = source_tx.rollback().await;
        return Err(AppError::BadRequest(format!(
            "Audit database lama menemukan {} kesalahan pemblokir; migrasi dibatalkan tanpa mengubah target.",
            dataset.audit.total_blocking_errors
        )));
    }

    crate::run_migrations(target_pool)
        .await
        .map_err(|err| AppError::Internal(format!("gagal menjalankan migrasi skema target: {err}")))?;

    let mut target_tx = target_pool.begin().await?;
    ensure_target_empty(&mut target_tx).await?;

    insert_users_chunked(&mut target_tx, &dataset.users).await?;
    insert_families_chunked(&mut target_tx, &dataset.families).await?;
    insert_persons_chunked(&mut target_tx, &dataset.persons).await?;
    sync_sequences(&mut target_tx).await?;

    target_tx.commit().await?;
    let _ = source_tx.rollback().await;

    sqlx::query(r#"ANALYZE "user", family, person"#)
        .execute(target_pool)
        .await?;

    let verification = verify_migrated_database(source_pool, target_pool, reference_date).await?;
    if !verification.passed {
        return Err(AppError::Internal(format!(
            "Verifikasi pasca-migrasi gagal: {}",
            verification.diagnostics.join("; ")
        )));
    }

    Ok(MigrationExecutionReport {
        migrated: true,
        audit: dataset.audit,
        verification,
    })
}

pub async fn upgrade_legacy_database_in_place(
    pool: &PgPool,
    reference_date: NaiveDate,
) -> Result<MigrationExecutionReport, AppError> {
    let existing_backups: Vec<String> = sqlx::query_scalar(
        r#"
        SELECT table_name
        FROM information_schema.tables
        WHERE table_schema = current_schema()
          AND table_name IN ('_legacy_backup_user', '_legacy_backup_family', '_legacy_backup_person')
        "#,
    )
    .fetch_all(pool)
    .await?;
    if !existing_backups.is_empty() {
        return Err(AppError::Conflict(format!(
            "Tabel backup sudah ada ({}); upgrade in-place dibatalkan agar snapshot lama tidak tertimpa.",
            existing_backups.join(", ")
        )));
    }

    let mut read_tx = begin_readonly_tx(pool).await?;
    let dataset = load_and_normalize(&mut read_tx).await?;
    let _ = read_tx.rollback().await;

    if !dataset.audit.ready_to_migrate {
        return Err(AppError::BadRequest(format!(
            "Audit database lama menemukan {} kesalahan pemblokir; upgrade dibatalkan tanpa mengubah tabel.",
            dataset.audit.total_blocking_errors
        )));
    }

    let mut tx = pool.begin().await?;

    // Preserve raw legacy rows before altering schema or normalizing data.
    sqlx::query(r#"CREATE TABLE _legacy_backup_user AS SELECT * FROM "user""#)
        .execute(&mut *tx)
        .await?;
    sqlx::query("CREATE TABLE _legacy_backup_family AS SELECT * FROM family")
        .execute(&mut *tx)
        .await?;
    sqlx::query("CREATE TABLE _legacy_backup_person AS SELECT * FROM person")
        .execute(&mut *tx)
        .await?;

    // Drop existing foreign keys on person (e.g. non-cascading legacy FK) before rewriting rows.
    let person_fks: Vec<String> = sqlx::query_scalar(
        r#"
        SELECT c.conname
        FROM pg_constraint c
        JOIN pg_class tbl ON tbl.oid = c.conrelid
        JOIN pg_namespace ns ON ns.oid = tbl.relnamespace
        WHERE ns.nspname = current_schema()
          AND tbl.relname = 'person'
          AND c.contype = 'f'
        "#,
    )
    .fetch_all(&mut *tx)
    .await?;
    for fk_name in person_fks {
        let escaped = fk_name.replace('"', "\"\"");
        sqlx::query(&format!(r#"ALTER TABLE person DROP CONSTRAINT "{escaped}""#))
            .execute(&mut *tx)
            .await?;
    }

    // Align column types, defaults, and timestamps with 20261223000001_initial_schema.sql.
    sqlx::raw_sql(
        r#"
        ALTER TABLE "user"
            ALTER COLUMN password TYPE TEXT,
            ALTER COLUMN role TYPE VARCHAR(10),
            ALTER COLUMN role SET DEFAULT '00';

        ALTER TABLE family
            ALTER COLUMN kk TYPE CHAR(16),
            ALTER COLUMN address TYPE VARCHAR(200),
            ALTER COLUMN address SET DEFAULT '',
            ALTER COLUMN rt TYPE VARCHAR(5),
            ALTER COLUMN rw TYPE VARCHAR(5),
            ALTER COLUMN kb TYPE VARCHAR(30),
            ALTER COLUMN kb SET DEFAULT 'Tidak Menggunakan',
            ALTER COLUMN status_hamil SET DEFAULT FALSE,
            ALTER COLUMN disability SET DEFAULT FALSE,
            ALTER COLUMN putus_sekolah SET DEFAULT FALSE,
            ADD COLUMN IF NOT EXISTS updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW();

        ALTER TABLE person
            ALTER COLUMN name TYPE VARCHAR(100),
            ALTER COLUMN nik TYPE CHAR(16),
            ALTER COLUMN gender TYPE VARCHAR(15),
            ALTER COLUMN disability TYPE VARCHAR(30),
            ALTER COLUMN disability SET DEFAULT 'Tidak',
            ALTER COLUMN pendidikan TYPE VARCHAR(50),
            ALTER COLUMN family_id TYPE CHAR(16),
            ALTER COLUMN status TYPE VARCHAR(20),
            ALTER COLUMN status SET DEFAULT 'Anak',
            ALTER COLUMN menikah TYPE VARCHAR(20),
            ALTER COLUMN menikah SET DEFAULT 'Belum Menikah',
            ALTER COLUMN pekerjaan TYPE VARCHAR(50),
            ALTER COLUMN pekerjaan SET DEFAULT 'Belum Bekerja';
        "#,
    )
    .execute(&mut *tx)
    .await?;

    // Update user rows in place by uid so legacy FKs (e.g. password_reset_token) stay valid.
    for chunk in dataset.users.chunks(INSERT_CHUNK_SIZE) {
        let uids: Vec<i32> = chunk.iter().map(|u| u.uid).collect();
        let emails: Vec<Option<&str>> = chunk.iter().map(|u| u.email.as_deref()).collect();
        let usernames: Vec<&str> = chunk.iter().map(|u| u.username.as_str()).collect();
        let passwords: Vec<&str> = chunk.iter().map(|u| u.password.as_str()).collect();
        let roles: Vec<&str> = chunk.iter().map(|u| u.role.as_str()).collect();

        sqlx::query(
            r#"
            UPDATE "user" AS u
            SET email = v.email,
                username = v.username,
                password = v.password,
                role = v.role
            FROM UNNEST(
                $1::int4[],
                $2::text[],
                $3::text[],
                $4::text[],
                $5::text[]
            ) AS v(uid, email, username, password, role)
            WHERE u.uid = v.uid
            "#,
        )
        .bind(&uids)
        .bind(&emails)
        .bind(&usernames)
        .bind(&passwords)
        .bind(&roles)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query("DELETE FROM person").execute(&mut *tx).await?;
    sqlx::query("DELETE FROM family").execute(&mut *tx).await?;
    insert_families_chunked(&mut tx, &dataset.families).await?;
    insert_persons_chunked(&mut tx, &dataset.persons).await?;

    sqlx::raw_sql(
        r#"
        ALTER TABLE "user"
            ALTER COLUMN username SET NOT NULL,
            ALTER COLUMN password SET NOT NULL,
            ALTER COLUMN role SET NOT NULL;

        ALTER TABLE family
            ALTER COLUMN kk SET NOT NULL,
            ALTER COLUMN address SET NOT NULL,
            ALTER COLUMN rt SET NOT NULL,
            ALTER COLUMN rw SET NOT NULL,
            ALTER COLUMN kb SET NOT NULL,
            ALTER COLUMN status_hamil SET NOT NULL,
            ALTER COLUMN disability SET NOT NULL,
            ALTER COLUMN putus_sekolah SET NOT NULL;

        ALTER TABLE person
            ALTER COLUMN name SET NOT NULL,
            ALTER COLUMN nik SET NOT NULL,
            ALTER COLUMN dob SET NOT NULL,
            ALTER COLUMN gender SET NOT NULL,
            ALTER COLUMN disability SET NOT NULL,
            ALTER COLUMN pendidikan SET NOT NULL,
            ALTER COLUMN family_id SET NOT NULL,
            ALTER COLUMN status SET NOT NULL,
            ALTER COLUMN menikah SET NOT NULL,
            ALTER COLUMN pekerjaan SET NOT NULL;

        ALTER TABLE person
            ADD CONSTRAINT person_family_id_fkey
            FOREIGN KEY (family_id) REFERENCES family(kk) ON DELETE CASCADE;
        "#,
    )
    .execute(&mut *tx)
    .await?;

    sync_sequences(&mut tx).await?;
    tx.commit().await?;

    crate::run_migrations(pool)
        .await
        .map_err(|err| AppError::Internal(format!("gagal menerapkan migrasi skema: {err}")))?;

    sqlx::query(r#"ANALYZE "user", family, person"#)
        .execute(pool)
        .await?;

    let verification = verify_against_dataset(&dataset, pool, reference_date).await?;
    if !verification.passed {
        return Err(AppError::Internal(format!(
            "Verifikasi pasca-upgrade in-place gagal: {}",
            verification.diagnostics.join("; ")
        )));
    }

    Ok(MigrationExecutionReport {
        migrated: true,
        audit: dataset.audit,
        verification,
    })
}

pub async fn verify_migrated_database(
    source_pool: &PgPool,
    target_pool: &PgPool,
    reference_date: NaiveDate,
) -> Result<MigrationVerificationReport, AppError> {
    let mut source_tx = begin_readonly_tx(source_pool).await?;
    let dataset = load_and_normalize(&mut source_tx).await?;
    let _ = source_tx.rollback().await;

    verify_against_dataset(&dataset, target_pool, reference_date).await
}

async fn verify_against_dataset(
    dataset: &NormalizedDataset,
    target_pool: &PgPool,
    reference_date: NaiveDate,
) -> Result<MigrationVerificationReport, AppError> {
    let mut diagnostics = Vec::new();
    if !dataset.audit.ready_to_migrate {
        diagnostics.push(format!(
            "Sumber masih memiliki {} kesalahan pemblokir pada audit.",
            dataset.audit.total_blocking_errors
        ));
    }

    let target_users = sqlx::query(
        r#"SELECT uid, username, email, password, role FROM "user" ORDER BY uid ASC"#,
    )
    .fetch_all(target_pool)
    .await?;
    let target_families = sqlx::query(
        r#"SELECT id, kk, address, rt, rw, kb, status_hamil, disability, putus_sekolah FROM family ORDER BY id ASC"#,
    )
    .fetch_all(target_pool)
    .await?;
    let target_persons = sqlx::query(
        r#"SELECT id, family_id, name, nik, dob, gender, disability, pendidikan, status, menikah, pekerjaan FROM person ORDER BY id ASC"#,
    )
    .fetch_all(target_pool)
    .await?;

    let target_counts = TableCounts {
        users: target_users.len(),
        families: target_families.len(),
        persons: target_persons.len(),
    };
    let row_counts_match = target_counts.users == dataset.users.len()
        && target_counts.families == dataset.families.len()
        && target_counts.persons == dataset.persons.len();
    if !row_counts_match {
        diagnostics.push(format!(
            "Jumlah baris tidak cocok: sumber(u={}, f={}, p={}) vs target(u={}, f={}, p={}).",
            dataset.users.len(),
            dataset.families.len(),
            dataset.persons.len(),
            target_counts.users,
            target_counts.families,
            target_counts.persons
        ));
    }

    let pk_and_natural_keys_match = check_pk_and_keys(
        dataset,
        &target_users,
        &target_families,
        &target_persons,
        &mut diagnostics,
    );

    let orphan_count: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)::bigint
        FROM person p
        LEFT JOIN family f ON f.kk = p.family_id
        WHERE f.kk IS NULL
        "#,
    )
    .fetch_one(target_pool)
    .await?;
    let zero_orphan_persons = orphan_count == 0;
    if !zero_orphan_persons {
        diagnostics.push(format!("Ditemukan {orphan_count} baris person yatim tanpa family."));
    }

    let flag_mismatch_count: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)::bigint
        FROM family f
        WHERE f.disability <> EXISTS (
                SELECT 1 FROM person p WHERE p.family_id = f.kk AND p.disability <> 'Tidak'
            )
           OR f.putus_sekolah <> EXISTS (
                SELECT 1 FROM person p WHERE p.family_id = f.kk AND p.pendidikan = 'Putus Sekolah'
            )
        "#,
    )
    .fetch_one(target_pool)
    .await?;
    let family_flags_consistent = flag_mismatch_count == 0;
    if !family_flags_consistent {
        diagnostics.push(format!(
            "Ditemukan {flag_mismatch_count} baris family dengan flag disability/putus_sekolah tidak konsisten."
        ));
    }

    let canonical_enums_only = check_canonical_enums(target_pool, &mut diagnostics).await?;
    let cascade_constraints_present =
        check_cascade_constraints(target_pool, &mut diagnostics).await?;
    let sequences = check_sequences(target_pool, &mut diagnostics).await?;
    let sequences_synchronized = sequences.iter().all(|s| s.ok);

    let (reports, all_13_reports_match, dashboard_summary_matches) =
        reconcile_reports_and_dashboard(dataset, target_pool, reference_date, &mut diagnostics)
            .await?;

    let checks = VerificationChecks {
        row_counts_match,
        pk_and_natural_keys_match,
        zero_orphan_persons,
        family_flags_consistent,
        canonical_enums_only,
        cascade_constraints_present,
        sequences_synchronized,
        all_13_reports_match,
        dashboard_summary_matches,
    };

    let passed = dataset.audit.ready_to_migrate
        && checks.row_counts_match
        && checks.pk_and_natural_keys_match
        && checks.zero_orphan_persons
        && checks.family_flags_consistent
        && checks.canonical_enums_only
        && checks.cascade_constraints_present
        && checks.sequences_synchronized
        && checks.all_13_reports_match
        && checks.dashboard_summary_matches;

    Ok(MigrationVerificationReport {
        passed,
        reference_date,
        source_counts: dataset.audit.source_counts.clone(),
        target_counts,
        checks,
        diagnostics,
        sequences,
        reports,
    })
}

async fn begin_readonly_tx(pool: &PgPool) -> Result<Transaction<'_, Postgres>, AppError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}

async fn ensure_legacy_tables_exist(tx: &mut Transaction<'_, Postgres>) -> Result<(), AppError> {
    let existing: Vec<String> = sqlx::query_scalar(
        r#"
        SELECT table_name
        FROM information_schema.tables
        WHERE table_schema = current_schema()
          AND table_name IN ('user', 'family', 'person')
        "#,
    )
    .fetch_all(&mut **tx)
    .await?;
    let set: HashSet<&str> = existing.iter().map(String::as_str).collect();
    for required in ["user", "family", "person"] {
        if !set.contains(required) {
            return Err(AppError::BadRequest(format!(
                "Tabel lama '{required}' tidak ditemukan di schema aktif."
            )));
        }
    }
    Ok(())
}

fn push_blocking(
    errors: &mut Vec<BlockingError>,
    total: &mut usize,
    table: &'static str,
    row_id: i32,
    field: &'static str,
    reason: String,
) {
    *total += 1;
    if errors.len() < MAX_REPORTED_ERRORS {
        errors.push(BlockingError {
            table,
            row_id,
            field,
            reason,
        });
    }
}

fn push_warning_sample(samples: &mut Vec<String>, kk: &str) {
    if samples.len() < MAX_WARNING_SAMPLES {
        samples.push(kk.to_string());
    }
}

fn strip_dot_zero(raw: &str) -> &str {
    if let Some(prefix) = raw.strip_suffix(".0")
        && !prefix.is_empty()
        && prefix.bytes().all(|b| b.is_ascii_digit())
    {
        return prefix;
    }
    raw
}

fn is_supported_password_hash(raw: &str) -> bool {
    raw.len() >= 50
        && (raw.starts_with("$2a$")
            || raw.starts_with("$2b$")
            || raw.starts_with("$2y$")
            || raw.starts_with("$argon2"))
}

async fn load_and_normalize(tx: &mut Transaction<'_, Postgres>) -> Result<NormalizedDataset, AppError> {
    ensure_legacy_tables_exist(tx).await?;

    let user_rows = sqlx::query(
        r#"
        SELECT uid, email, username, password, role
        FROM "user"
        ORDER BY uid ASC
        "#,
    )
    .persistent(false)
    .fetch_all(&mut **tx)
    .await?;

    let family_rows = sqlx::query(
        r#"
        SELECT id, kk, address, rt, rw, kb, status_hamil, disability, putus_sekolah
        FROM family
        ORDER BY id ASC
        "#,
    )
    .persistent(false)
    .fetch_all(&mut **tx)
    .await?;

    let person_rows = sqlx::query(
        r#"
        SELECT id, name, nik, dob, gender, disability, pendidikan, family_id, status, menikah, pekerjaan
        FROM person
        ORDER BY id ASC
        "#,
    )
    .persistent(false)
    .fetch_all(&mut **tx)
    .await?;

    let source_counts = TableCounts {
        users: user_rows.len(),
        families: family_rows.len(),
        persons: person_rows.len(),
    };

    let mut fixes = NormalizationFixes::default();
    let mut warnings = StructuralWarnings::default();
    let mut blocking_errors = Vec::new();
    let mut total_blocking_errors = 0usize;

    let mut users = Vec::with_capacity(user_rows.len());
    let mut seen_usernames = HashSet::with_capacity(user_rows.len());

    for row in &user_rows {
        let uid: i32 = row.get("uid");
        let email_raw: Option<String> = row.get("email");
        let username_raw: Option<String> = row.get("username");
        let password_raw: Option<String> = row.get("password");
        let role_raw: Option<String> = row.get("role");

        let mut ok = true;

        let username = match username_raw.as_deref().map(str::trim) {
            Some(u) if !u.is_empty() && u.chars().count() <= 80 => {
                if !seen_usernames.insert(u.to_string()) {
                    push_blocking(
                        &mut blocking_errors,
                        &mut total_blocking_errors,
                        "user",
                        uid,
                        "username",
                        "Username duplikat setelah trim.".to_string(),
                    );
                    ok = false;
                }
                u.to_string()
            }
            _ => {
                push_blocking(
                    &mut blocking_errors,
                    &mut total_blocking_errors,
                    "user",
                    uid,
                    "username",
                    "Username NULL, kosong, atau melebihi 80 karakter.".to_string(),
                );
                ok = false;
                String::new()
            }
        };

        let email = match email_raw.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(e) if e.chars().count() <= 120 => Some(e.to_string()),
            Some(_) => {
                push_blocking(
                    &mut blocking_errors,
                    &mut total_blocking_errors,
                    "user",
                    uid,
                    "email",
                    "Email melebihi 120 karakter.".to_string(),
                );
                ok = false;
                None
            }
        };

        let password = match password_raw {
            Some(p) if is_supported_password_hash(&p) => p,
            _ => {
                push_blocking(
                    &mut blocking_errors,
                    &mut total_blocking_errors,
                    "user",
                    uid,
                    "password",
                    "Hash password tidak didukung (wajib bcrypt $2a$/$2b$/$2y$ atau Argon2, panjang >= 50).".to_string(),
                );
                ok = false;
                String::new()
            }
        };

        let role = match role_raw.as_deref().map(str::trim) {
            Some("00") => {
                warnings.inactive_role_00_users += 1;
                if role_raw.as_deref() != Some("00") {
                    fixes.user_role_normalized += 1;
                }
                "00".to_string()
            }
            Some(r) => match Role::parse(r) {
                Ok(parsed) => {
                    let canonical = parsed.as_str();
                    if role_raw.as_deref() != Some(canonical.as_str()) {
                        fixes.user_role_normalized += 1;
                    }
                    canonical
                }
                Err(err) => {
                    push_blocking(
                        &mut blocking_errors,
                        &mut total_blocking_errors,
                        "user",
                        uid,
                        "role",
                        err.to_string(),
                    );
                    ok = false;
                    String::new()
                }
            },
            None => {
                push_blocking(
                    &mut blocking_errors,
                    &mut total_blocking_errors,
                    "user",
                    uid,
                    "role",
                    "Role bernilai NULL.".to_string(),
                );
                ok = false;
                String::new()
            }
        };

        if ok {
            users.push(CleanUser {
                uid,
                email,
                username,
                password,
                role,
            });
        }
    }

    let mut families = Vec::with_capacity(family_rows.len());
    let mut legacy_flags_by_kk: HashMap<String, (Option<bool>, Option<bool>)> =
        HashMap::with_capacity(family_rows.len());
    let mut seen_kks = HashSet::with_capacity(family_rows.len());

    for row in &family_rows {
        let id: i32 = row.get("id");
        let kk_raw: Option<String> = row.get("kk");
        let address_raw: Option<String> = row.get("address");
        let rt_raw: Option<String> = row.get("rt");
        let rw_raw: Option<String> = row.get("rw");
        let kb_raw: Option<String> = row.get("kb");
        let status_hamil_raw: Option<bool> = row.get("status_hamil");
        let legacy_dis: Option<bool> = row.get("disability");
        let legacy_ps: Option<bool> = row.get("putus_sekolah");

        let mut ok = true;

        let kk = match kk_raw.as_deref() {
            Some(raw) => match validate_16_digits(raw, "kk") {
                Ok(clean) => {
                    if !seen_kks.insert(clean.clone()) {
                        push_blocking(
                            &mut blocking_errors,
                            &mut total_blocking_errors,
                            "family",
                            id,
                            "kk",
                            "Nomor KK duplikat.".to_string(),
                        );
                        ok = false;
                    }
                    clean
                }
                Err(err) => {
                    push_blocking(
                        &mut blocking_errors,
                        &mut total_blocking_errors,
                        "family",
                        id,
                        "kk",
                        err.to_string(),
                    );
                    ok = false;
                    String::new()
                }
            },
            None => {
                push_blocking(
                    &mut blocking_errors,
                    &mut total_blocking_errors,
                    "family",
                    id,
                    "kk",
                    "Nomor KK bernilai NULL.".to_string(),
                );
                ok = false;
                String::new()
            }
        };

        let rw = match rw_raw.as_deref() {
            Some(raw) => {
                let candidate = strip_dot_zero(raw.trim());
                match normalize_rw(candidate) {
                    Ok(clean) => {
                        if rw_raw.as_deref() != Some(clean.as_str()) {
                            fixes.family_rw_normalized += 1;
                        }
                        clean
                    }
                    Err(err) => {
                        push_blocking(
                            &mut blocking_errors,
                            &mut total_blocking_errors,
                            "family",
                            id,
                            "rw",
                            err.to_string(),
                        );
                        ok = false;
                        String::new()
                    }
                }
            }
            None => {
                push_blocking(
                    &mut blocking_errors,
                    &mut total_blocking_errors,
                    "family",
                    id,
                    "rw",
                    "RW bernilai NULL.".to_string(),
                );
                ok = false;
                String::new()
            }
        };

        let rt = match rt_raw.as_deref().map(str::trim) {
            None | Some("") => {
                fixes.family_rt_normalized += 1;
                "00".to_string()
            }
            Some(raw) if raw.eq_ignore_ascii_case("nan") => {
                fixes.family_rt_normalized += 1;
                "00".to_string()
            }
            Some(raw) => {
                let candidate = strip_dot_zero(raw);
                match normalize_rt(candidate) {
                    Ok(clean) => {
                        if rt_raw.as_deref() != Some(clean.as_str()) {
                            fixes.family_rt_normalized += 1;
                        }
                        clean
                    }
                    Err(err) => {
                        push_blocking(
                            &mut blocking_errors,
                            &mut total_blocking_errors,
                            "family",
                            id,
                            "rt",
                            err.to_string(),
                        );
                        ok = false;
                        String::new()
                    }
                }
            }
        };

        let address = match address_raw.as_deref() {
            None => {
                fixes.family_address_normalized += 1;
                String::new()
            }
            Some(raw) => {
                let trimmed = raw.trim();
                if trimmed.chars().count() > 200 {
                    push_blocking(
                        &mut blocking_errors,
                        &mut total_blocking_errors,
                        "family",
                        id,
                        "address",
                        "Alamat melebihi 200 karakter.".to_string(),
                    );
                    ok = false;
                    String::new()
                } else {
                    if trimmed != raw {
                        fixes.family_address_normalized += 1;
                    }
                    trimmed.to_string()
                }
            }
        };

        let kb_input = kb_raw.as_deref().unwrap_or("");
        let kb = match normalize_kb(kb_input) {
            Ok(canonical) => {
                if kb_raw.as_deref() != Some(canonical) {
                    fixes.family_kb_normalized += 1;
                }
                canonical.to_string()
            }
            Err(err) => {
                push_blocking(
                    &mut blocking_errors,
                    &mut total_blocking_errors,
                    "family",
                    id,
                    "kb",
                    err.to_string(),
                );
                ok = false;
                String::new()
            }
        };

        let status_hamil = match status_hamil_raw {
            Some(v) => v,
            None => {
                fixes.family_status_hamil_defaulted += 1;
                false
            }
        };

        if ok {
            legacy_flags_by_kk.insert(kk.clone(), (legacy_dis, legacy_ps));
            families.push(CleanFamily {
                id,
                kk,
                address,
                rt,
                rw,
                kb,
                status_hamil,
                disability: false,
                putus_sekolah: false,
            });
        }
    }

    let mut persons = Vec::with_capacity(person_rows.len());
    let mut seen_niks = HashSet::with_capacity(person_rows.len());
    let mut members_by_kk: HashMap<String, Vec<usize>> = HashMap::new();

    for row in &person_rows {
        let id: i32 = row.get("id");
        let name_raw: Option<String> = row.get("name");
        let nik_raw: Option<String> = row.get("nik");
        let dob_raw: Option<NaiveDate> = row.get("dob");
        let gender_raw: Option<String> = row.get("gender");
        let disability_raw: Option<String> = row.get("disability");
        let pendidikan_raw: Option<String> = row.get("pendidikan");
        let family_id_raw: Option<String> = row.get("family_id");
        let status_raw: Option<String> = row.get("status");
        let menikah_raw: Option<String> = row.get("menikah");
        let pekerjaan_raw: Option<String> = row.get("pekerjaan");

        let mut ok = true;

        let family_id = match family_id_raw.as_deref().map(str::trim) {
            Some(kk) if seen_kks.contains(kk) => kk.to_string(),
            Some(_) => {
                push_blocking(
                    &mut blocking_errors,
                    &mut total_blocking_errors,
                    "person",
                    id,
                    "family_id",
                    "Referensi family_id tidak ditemukan di tabel family (yatim).".to_string(),
                );
                ok = false;
                String::new()
            }
            None => {
                push_blocking(
                    &mut blocking_errors,
                    &mut total_blocking_errors,
                    "person",
                    id,
                    "family_id",
                    "family_id bernilai NULL.".to_string(),
                );
                ok = false;
                String::new()
            }
        };

        let name = match name_raw.as_deref().map(str::trim) {
            Some(n) if !n.is_empty() && n.chars().count() <= 100 && n.len() <= 100 => n.to_string(),
            _ => {
                push_blocking(
                    &mut blocking_errors,
                    &mut total_blocking_errors,
                    "person",
                    id,
                    "name",
                    "Nama NULL, kosong, atau melebihi 100 karakter.".to_string(),
                );
                ok = false;
                String::new()
            }
        };

        let nik = match nik_raw.as_deref() {
            Some(raw) => match validate_16_digits(raw, "nik") {
                Ok(clean) => {
                    if !seen_niks.insert(clean.clone()) {
                        push_blocking(
                            &mut blocking_errors,
                            &mut total_blocking_errors,
                            "person",
                            id,
                            "nik",
                            "NIK duplikat.".to_string(),
                        );
                        ok = false;
                    }
                    clean
                }
                Err(err) => {
                    push_blocking(
                        &mut blocking_errors,
                        &mut total_blocking_errors,
                        "person",
                        id,
                        "nik",
                        err.to_string(),
                    );
                    ok = false;
                    String::new()
                }
            },
            None => {
                push_blocking(
                    &mut blocking_errors,
                    &mut total_blocking_errors,
                    "person",
                    id,
                    "nik",
                    "NIK bernilai NULL.".to_string(),
                );
                ok = false;
                String::new()
            }
        };

        let dob = match dob_raw {
            Some(d) if (1850..=2100).contains(&d.year()) => d,
            Some(_) => {
                push_blocking(
                    &mut blocking_errors,
                    &mut total_blocking_errors,
                    "person",
                    id,
                    "dob",
                    "Tanggal lahir di luar rentang 1850-2100.".to_string(),
                );
                ok = false;
                NaiveDate::from_ymd_opt(1900, 1, 1).expect("valid fallback date")
            }
            None => {
                push_blocking(
                    &mut blocking_errors,
                    &mut total_blocking_errors,
                    "person",
                    id,
                    "dob",
                    "Tanggal lahir bernilai NULL.".to_string(),
                );
                ok = false;
                NaiveDate::from_ymd_opt(1900, 1, 1).expect("valid fallback date")
            }
        };

        let gender = match gender_raw.as_deref() {
            Some(raw) => match normalize_gender(raw) {
                Ok(canonical) => {
                    if gender_raw.as_deref() != Some(canonical) {
                        fixes.person_gender_normalized += 1;
                    }
                    canonical.to_string()
                }
                Err(err) => {
                    push_blocking(
                        &mut blocking_errors,
                        &mut total_blocking_errors,
                        "person",
                        id,
                        "gender",
                        err.to_string(),
                    );
                    ok = false;
                    String::new()
                }
            },
            None => {
                push_blocking(
                    &mut blocking_errors,
                    &mut total_blocking_errors,
                    "person",
                    id,
                    "gender",
                    "Jenis kelamin bernilai NULL.".to_string(),
                );
                ok = false;
                String::new()
            }
        };

        let disability_in = disability_raw.as_deref().unwrap_or("");
        let disability = match normalize_disability(disability_in) {
            Ok(canonical) => {
                if disability_raw.as_deref() != Some(canonical) {
                    fixes.person_disability_normalized += 1;
                }
                canonical.to_string()
            }
            Err(err) => {
                push_blocking(
                    &mut blocking_errors,
                    &mut total_blocking_errors,
                    "person",
                    id,
                    "disability",
                    err.to_string(),
                );
                ok = false;
                String::new()
            }
        };

        let pendidikan = match pendidikan_raw.as_deref() {
            Some(raw) => match normalize_pendidikan(raw) {
                Ok(canonical) => {
                    if pendidikan_raw.as_deref() != Some(canonical) {
                        fixes.person_pendidikan_normalized += 1;
                    }
                    canonical.to_string()
                }
                Err(err) => {
                    push_blocking(
                        &mut blocking_errors,
                        &mut total_blocking_errors,
                        "person",
                        id,
                        "pendidikan",
                        err.to_string(),
                    );
                    ok = false;
                    String::new()
                }
            },
            None => {
                push_blocking(
                    &mut blocking_errors,
                    &mut total_blocking_errors,
                    "person",
                    id,
                    "pendidikan",
                    "Pendidikan bernilai NULL.".to_string(),
                );
                ok = false;
                String::new()
            }
        };

        let status = match status_raw.as_deref().map(str::trim) {
            None | Some("") => {
                fixes.person_status_normalized += 1;
                "Anak".to_string()
            }
            Some(raw) => match normalize_status_hubungan(raw) {
                Ok(canonical) => {
                    if status_raw.as_deref() != Some(canonical) {
                        fixes.person_status_normalized += 1;
                    }
                    canonical.to_string()
                }
                Err(err) => {
                    push_blocking(
                        &mut blocking_errors,
                        &mut total_blocking_errors,
                        "person",
                        id,
                        "status",
                        err.to_string(),
                    );
                    ok = false;
                    String::new()
                }
            },
        };

        let menikah = match menikah_raw.as_deref().map(str::trim) {
            None | Some("") => {
                fixes.person_menikah_normalized += 1;
                "Belum Menikah".to_string()
            }
            Some(raw) => match normalize_menikah(raw) {
                Ok(canonical) => {
                    if menikah_raw.as_deref() != Some(canonical) {
                        fixes.person_menikah_normalized += 1;
                    }
                    canonical.to_string()
                }
                Err(err) => {
                    push_blocking(
                        &mut blocking_errors,
                        &mut total_blocking_errors,
                        "person",
                        id,
                        "menikah",
                        err.to_string(),
                    );
                    ok = false;
                    String::new()
                }
            },
        };

        let pekerjaan = match pekerjaan_raw.as_deref().map(str::trim) {
            None | Some("") => {
                fixes.person_pekerjaan_normalized += 1;
                "Belum bekerja".to_string()
            }
            Some(raw) => match normalize_pekerjaan(raw) {
                Ok(canonical) => {
                    if pekerjaan_raw.as_deref() != Some(canonical) {
                        fixes.person_pekerjaan_normalized += 1;
                    }
                    canonical.to_string()
                }
                Err(err) => {
                    push_blocking(
                        &mut blocking_errors,
                        &mut total_blocking_errors,
                        "person",
                        id,
                        "pekerjaan",
                        err.to_string(),
                    );
                    ok = false;
                    String::new()
                }
            },
        };

        if ok {
            let idx = persons.len();
            members_by_kk.entry(family_id.clone()).or_default().push(idx);
            persons.push(CleanPerson {
                id,
                family_id,
                name,
                nik,
                dob,
                gender,
                disability,
                pendidikan,
                status,
                menikah,
                pekerjaan,
            });
        }
    }

    for family in &mut families {
        let member_indices = members_by_kk.get(&family.kk);
        let Some(indices) = member_indices else {
            family.disability = false;
            family.putus_sekolah = false;
            warnings.empty_families += 1;
            push_warning_sample(&mut warnings.empty_family_kk_samples, &family.kk);
            if let Some((legacy_dis, legacy_ps)) = legacy_flags_by_kk.get(&family.kk) {
                if *legacy_dis != Some(false) {
                    fixes.recomputed_disability_fixes += 1;
                }
                if *legacy_ps != Some(false) {
                    fixes.recomputed_putus_sekolah_fixes += 1;
                }
            }
            continue;
        };

        let (dis, ps) = compute_family_flags(
            indices
                .iter()
                .map(|&i| (persons[i].disability.as_str(), persons[i].pendidikan.as_str())),
        );
        family.disability = dis;
        family.putus_sekolah = ps;

        if let Some((legacy_dis, legacy_ps)) = legacy_flags_by_kk.get(&family.kk) {
            if *legacy_dis != Some(dis) {
                fixes.recomputed_disability_fixes += 1;
            }
            if *legacy_ps != Some(ps) {
                fixes.recomputed_putus_sekolah_fixes += 1;
            }
        }

        let mut head_count = 0usize;
        let mut wife_count = 0usize;
        let mut additional_count = 0usize;
        for &i in indices {
            match persons[i].status.as_str() {
                "Kepala Keluarga" => head_count += 1,
                "Istri" => wife_count += 1,
                _ => additional_count += 1,
            }
        }
        if head_count == 0 {
            warnings.headless_families += 1;
            push_warning_sample(&mut warnings.headless_family_kk_samples, &family.kk);
        } else if head_count > 1 {
            warnings.duplicate_head_families += 1;
            push_warning_sample(&mut warnings.duplicate_head_kk_samples, &family.kk);
        }
        if wife_count > 1 {
            warnings.duplicate_wife_families += 1;
            push_warning_sample(&mut warnings.duplicate_wife_kk_samples, &family.kk);
        }
        if additional_count > 10 {
            warnings.over_capacity_families += 1;
            push_warning_sample(&mut warnings.over_capacity_kk_samples, &family.kk);
        }
    }

    let audit = MigrationAuditReport {
        ready_to_migrate: total_blocking_errors == 0,
        source_counts,
        normalization_fixes: fixes,
        structural_warnings: warnings,
        total_blocking_errors,
        blocking_errors,
    };

    Ok(NormalizedDataset {
        users,
        families,
        persons,
        audit,
    })
}

async fn ensure_target_empty(tx: &mut Transaction<'_, Postgres>) -> Result<(), AppError> {
    let user_cnt: i64 = sqlx::query_scalar(r#"SELECT COUNT(*)::bigint FROM "user""#)
        .fetch_one(&mut **tx)
        .await?;
    let fam_cnt: i64 = sqlx::query_scalar("SELECT COUNT(*)::bigint FROM family")
        .fetch_one(&mut **tx)
        .await?;
    let person_cnt: i64 = sqlx::query_scalar("SELECT COUNT(*)::bigint FROM person")
        .fetch_one(&mut **tx)
        .await?;

    if user_cnt > 0 || fam_cnt > 0 || person_cnt > 0 {
        return Err(AppError::Conflict(format!(
            "Database target tidak kosong (user={user_cnt}, family={fam_cnt}, person={person_cnt}). Gunakan database/schema target yang kosong."
        )));
    }
    Ok(())
}

async fn insert_users_chunked(
    tx: &mut Transaction<'_, Postgres>,
    users: &[CleanUser],
) -> Result<(), AppError> {
    for chunk in users.chunks(INSERT_CHUNK_SIZE) {
        let uids: Vec<i32> = chunk.iter().map(|u| u.uid).collect();
        let emails: Vec<Option<&str>> = chunk.iter().map(|u| u.email.as_deref()).collect();
        let usernames: Vec<&str> = chunk.iter().map(|u| u.username.as_str()).collect();
        let passwords: Vec<&str> = chunk.iter().map(|u| u.password.as_str()).collect();
        let roles: Vec<&str> = chunk.iter().map(|u| u.role.as_str()).collect();

        sqlx::query(
            r#"
            INSERT INTO "user" (uid, email, username, password, role)
            SELECT * FROM UNNEST(
                $1::int4[],
                $2::text[],
                $3::text[],
                $4::text[],
                $5::text[]
            )
            "#,
        )
        .bind(&uids)
        .bind(&emails)
        .bind(&usernames)
        .bind(&passwords)
        .bind(&roles)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

async fn insert_families_chunked(
    tx: &mut Transaction<'_, Postgres>,
    families: &[CleanFamily],
) -> Result<(), AppError> {
    for chunk in families.chunks(INSERT_CHUNK_SIZE) {
        let ids: Vec<i32> = chunk.iter().map(|f| f.id).collect();
        let kks: Vec<&str> = chunk.iter().map(|f| f.kk.as_str()).collect();
        let addrs: Vec<&str> = chunk.iter().map(|f| f.address.as_str()).collect();
        let rts: Vec<&str> = chunk.iter().map(|f| f.rt.as_str()).collect();
        let rws: Vec<&str> = chunk.iter().map(|f| f.rw.as_str()).collect();
        let kbs: Vec<&str> = chunk.iter().map(|f| f.kb.as_str()).collect();
        let hamils: Vec<bool> = chunk.iter().map(|f| f.status_hamil).collect();
        let diss: Vec<bool> = chunk.iter().map(|f| f.disability).collect();
        let pss: Vec<bool> = chunk.iter().map(|f| f.putus_sekolah).collect();

        sqlx::query(
            r#"
            INSERT INTO family (
                id, kk, address, rt, rw, kb, status_hamil, disability, putus_sekolah, updated_at
            )
            SELECT t.id, t.kk, t.address, t.rt, t.rw, t.kb, t.status_hamil, t.disability, t.putus_sekolah, NOW()
            FROM UNNEST(
                $1::int4[],
                $2::text[],
                $3::text[],
                $4::text[],
                $5::text[],
                $6::text[],
                $7::bool[],
                $8::bool[],
                $9::bool[]
            ) AS t(id, kk, address, rt, rw, kb, status_hamil, disability, putus_sekolah)
            "#,
        )
        .bind(&ids)
        .bind(&kks)
        .bind(&addrs)
        .bind(&rts)
        .bind(&rws)
        .bind(&kbs)
        .bind(&hamils)
        .bind(&diss)
        .bind(&pss)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

async fn insert_persons_chunked(
    tx: &mut Transaction<'_, Postgres>,
    persons: &[CleanPerson],
) -> Result<(), AppError> {
    for chunk in persons.chunks(INSERT_CHUNK_SIZE) {
        let ids: Vec<i32> = chunk.iter().map(|p| p.id).collect();
        let fam_ids: Vec<&str> = chunk.iter().map(|p| p.family_id.as_str()).collect();
        let names: Vec<&str> = chunk.iter().map(|p| p.name.as_str()).collect();
        let niks: Vec<&str> = chunk.iter().map(|p| p.nik.as_str()).collect();
        let dobs: Vec<NaiveDate> = chunk.iter().map(|p| p.dob).collect();
        let genders: Vec<&str> = chunk.iter().map(|p| p.gender.as_str()).collect();
        let diss: Vec<&str> = chunk.iter().map(|p| p.disability.as_str()).collect();
        let pends: Vec<&str> = chunk.iter().map(|p| p.pendidikan.as_str()).collect();
        let statuses: Vec<&str> = chunk.iter().map(|p| p.status.as_str()).collect();
        let menikahs: Vec<&str> = chunk.iter().map(|p| p.menikah.as_str()).collect();
        let jobs: Vec<&str> = chunk.iter().map(|p| p.pekerjaan.as_str()).collect();

        sqlx::query(
            r#"
            INSERT INTO person (
                id, family_id, name, nik, dob, gender, disability, pendidikan, status, menikah, pekerjaan
            )
            SELECT * FROM UNNEST(
                $1::int4[],
                $2::text[],
                $3::text[],
                $4::text[],
                $5::date[],
                $6::text[],
                $7::text[],
                $8::text[],
                $9::text[],
                $10::text[],
                $11::text[]
            )
            "#,
        )
        .bind(&ids)
        .bind(&fam_ids)
        .bind(&names)
        .bind(&niks)
        .bind(&dobs)
        .bind(&genders)
        .bind(&diss)
        .bind(&pends)
        .bind(&statuses)
        .bind(&menikahs)
        .bind(&jobs)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

async fn sync_sequences(tx: &mut Transaction<'_, Postgres>) -> Result<(), AppError> {
    sqlx::query(
        r#"
        SELECT setval(
            pg_get_serial_sequence('"user"', 'uid'),
            COALESCE((SELECT MAX(uid) FROM "user"), 1),
            EXISTS (SELECT 1 FROM "user")
        )
        "#,
    )
    .execute(&mut **tx)
    .await?;

    sqlx::query(
        r#"
        SELECT setval(
            pg_get_serial_sequence('family', 'id'),
            COALESCE((SELECT MAX(id) FROM family), 1),
            EXISTS (SELECT 1 FROM family)
        )
        "#,
    )
    .execute(&mut **tx)
    .await?;

    sqlx::query(
        r#"
        SELECT setval(
            pg_get_serial_sequence('person', 'id'),
            COALESCE((SELECT MAX(id) FROM person), 1),
            EXISTS (SELECT 1 FROM person)
        )
        "#,
    )
    .execute(&mut **tx)
    .await?;

    Ok(())
}

fn check_pk_and_keys(
    dataset: &NormalizedDataset,
    target_users: &[sqlx::postgres::PgRow],
    target_families: &[sqlx::postgres::PgRow],
    target_persons: &[sqlx::postgres::PgRow],
    diagnostics: &mut Vec<String>,
) -> bool {
    let mut ok = true;

    let src_users = dataset.users.iter().map(|u| {
        (
            u.uid,
            u.username.as_str(),
            u.email.as_deref(),
            u.password.as_str(),
            u.role.as_str(),
        )
    });
    let dst_users: Vec<_> = target_users
        .iter()
        .map(|r| {
            (
                r.get::<i32, _>("uid"),
                r.get::<String, _>("username").trim().to_string(),
                r.get::<Option<String>, _>("email"),
                r.get::<String, _>("password"),
                r.get::<String, _>("role"),
            )
        })
        .collect();
    let password_matches = |src_pw: &str, dst_pw: &str| {
        src_pw == dst_pw
            || ((src_pw.starts_with("$2a$")
                || src_pw.starts_with("$2b$")
                || src_pw.starts_with("$2y$"))
                && dst_pw.starts_with("$argon2id$"))
    };
    if dataset.users.len() != dst_users.len()
        || src_users.zip(dst_users.iter()).any(|(s, d)| {
            s.0 != d.0
                || s.1 != d.1
                || s.2 != d.2.as_deref()
                || !password_matches(s.3, &d.3)
                || s.4 != d.4
        })
    {
        diagnostics.push("Data user (uid, username, email, password, role) tidak identik antara sumber dan target.".to_string());
        ok = false;
    }

    let src_fams = dataset.families.iter().map(|f| {
        (
            f.id,
            f.kk.as_str(),
            f.address.as_str(),
            f.rt.as_str(),
            f.rw.as_str(),
            f.kb.as_str(),
            f.status_hamil,
            f.disability,
            f.putus_sekolah,
        )
    });
    let dst_fams: Vec<_> = target_families
        .iter()
        .map(|r| {
            (
                r.get::<i32, _>("id"),
                r.get::<String, _>("kk").trim().to_string(),
                r.get::<String, _>("address"),
                r.get::<String, _>("rt"),
                r.get::<String, _>("rw"),
                r.get::<String, _>("kb"),
                r.get::<bool, _>("status_hamil"),
                r.get::<bool, _>("disability"),
                r.get::<bool, _>("putus_sekolah"),
            )
        })
        .collect();
    if dataset.families.len() != dst_fams.len()
        || src_fams.zip(dst_fams.iter()).any(|(s, d)| {
            s.0 != d.0
                || s.1 != d.1
                || s.2 != d.2
                || s.3 != d.3
                || s.4 != d.4
                || s.5 != d.5
                || s.6 != d.6
                || s.7 != d.7
                || s.8 != d.8
        })
    {
        diagnostics.push("Data family (id, kk, address, rt, rw, kb, flags) tidak identik antara sumber dan target.".to_string());
        ok = false;
    }

    let src_persons = dataset.persons.iter().map(|p| {
        (
            p.id,
            p.family_id.as_str(),
            p.name.as_str(),
            p.nik.as_str(),
            p.dob,
            p.gender.as_str(),
            p.disability.as_str(),
            p.pendidikan.as_str(),
            p.status.as_str(),
            p.menikah.as_str(),
            p.pekerjaan.as_str(),
        )
    });
    let dst_persons: Vec<_> = target_persons
        .iter()
        .map(|r| {
            (
                r.get::<i32, _>("id"),
                r.get::<String, _>("family_id").trim().to_string(),
                r.get::<String, _>("name"),
                r.get::<String, _>("nik").trim().to_string(),
                r.get::<NaiveDate, _>("dob"),
                r.get::<String, _>("gender"),
                r.get::<String, _>("disability"),
                r.get::<String, _>("pendidikan"),
                r.get::<String, _>("status"),
                r.get::<String, _>("menikah"),
                r.get::<String, _>("pekerjaan"),
            )
        })
        .collect();
    if dataset.persons.len() != dst_persons.len()
        || src_persons.zip(dst_persons.iter()).any(|(s, d)| {
            s.0 != d.0
                || s.1 != d.1
                || s.2 != d.2
                || s.3 != d.3
                || s.4 != d.4
                || s.5 != d.5
                || s.6 != d.6
                || s.7 != d.7
                || s.8 != d.8
                || s.9 != d.9
                || s.10 != d.10
        })
    {
        diagnostics.push("Data person (id, family_id, name, nik, dob, biodata) tidak identik antara sumber dan target.".to_string());
        ok = false;
    }

    ok
}

async fn check_canonical_enums(
    target_pool: &PgPool,
    diagnostics: &mut Vec<String>,
) -> Result<bool, AppError> {
    let kb_allowed: Vec<&str> = KB_METHODS
        .iter()
        .copied()
        .chain(std::iter::once(KB_NONE))
        .collect();
    let checks: [(&str, i64); 7] = [
        (
            "family.kb",
            sqlx::query_scalar("SELECT COUNT(*)::bigint FROM family WHERE NOT (kb = ANY($1))")
                .bind(&kb_allowed)
                .fetch_one(target_pool)
                .await?,
        ),
        (
            "person.gender",
            sqlx::query_scalar(
                "SELECT COUNT(*)::bigint FROM person WHERE gender NOT IN ('Laki-laki', 'Perempuan')",
            )
            .fetch_one(target_pool)
            .await?,
        ),
        (
            "person.menikah",
            sqlx::query_scalar(
                "SELECT COUNT(*)::bigint FROM person WHERE menikah NOT IN ('Belum Menikah', 'Menikah', 'Cerai')",
            )
            .fetch_one(target_pool)
            .await?,
        ),
        (
            "person.disability",
            sqlx::query_scalar(
                "SELECT COUNT(*)::bigint FROM person WHERE NOT (disability = ANY($1))",
            )
            .bind(CANONICAL_DISABILITIES.as_slice())
            .fetch_one(target_pool)
            .await?,
        ),
        (
            "person.pendidikan",
            sqlx::query_scalar(
                "SELECT COUNT(*)::bigint FROM person WHERE NOT (pendidikan = ANY($1))",
            )
            .bind(CANONICAL_PENDIDIKAN.as_slice())
            .fetch_one(target_pool)
            .await?,
        ),
        (
            "person.status",
            sqlx::query_scalar(
                "SELECT COUNT(*)::bigint FROM person WHERE NOT (status = ANY($1))",
            )
            .bind(CANONICAL_STATUS_HUBUNGAN.as_slice())
            .fetch_one(target_pool)
            .await?,
        ),
        (
            "person.pekerjaan",
            sqlx::query_scalar(
                "SELECT COUNT(*)::bigint FROM person WHERE NOT (pekerjaan = ANY($1))",
            )
            .bind(CANONICAL_PEKERJAAN.as_slice())
            .fetch_one(target_pool)
            .await?,
        ),
    ];

    let mut ok = true;
    for (label, invalid_count) in checks {
        if invalid_count > 0 {
            diagnostics.push(format!(
                "Kolom {label} masih memiliki {invalid_count} nilai non-kanonik."
            ));
            ok = false;
        }
    }
    Ok(ok)
}

async fn check_cascade_constraints(
    target_pool: &PgPool,
    diagnostics: &mut Vec<String>,
) -> Result<bool, AppError> {
    let person_fk_cascade: Option<String> = sqlx::query_scalar(
        r#"
        SELECT c.confdeltype::text
        FROM pg_constraint c
        JOIN pg_class tbl ON tbl.oid = c.conrelid
        JOIN pg_class ref_tbl ON ref_tbl.oid = c.confrelid
        JOIN pg_namespace ns ON ns.oid = tbl.relnamespace
        WHERE ns.nspname = current_schema()
          AND tbl.relname = 'person'
          AND ref_tbl.relname = 'family'
          AND c.contype = 'f'
        LIMIT 1
        "#,
    )
    .fetch_optional(target_pool)
    .await?;

    let session_fk_cascade: Option<String> = sqlx::query_scalar(
        r#"
        SELECT c.confdeltype::text
        FROM pg_constraint c
        JOIN pg_class tbl ON tbl.oid = c.conrelid
        JOIN pg_class ref_tbl ON ref_tbl.oid = c.confrelid
        JOIN pg_namespace ns ON ns.oid = tbl.relnamespace
        WHERE ns.nspname = current_schema()
          AND tbl.relname = 'user_sessions'
          AND ref_tbl.relname = 'user'
          AND c.contype = 'f'
        LIMIT 1
        "#,
    )
    .fetch_optional(target_pool)
    .await?;

    let mut ok = true;
    if person_fk_cascade.as_deref() != Some("c") {
        diagnostics.push("Foreign key person -> family tidak memiliki ON DELETE CASCADE.".to_string());
        ok = false;
    }
    if session_fk_cascade.as_deref() != Some("c") {
        diagnostics.push("Foreign key user_sessions -> user tidak memiliki ON DELETE CASCADE.".to_string());
        ok = false;
    }
    Ok(ok)
}

async fn check_sequences(
    target_pool: &PgPool,
    diagnostics: &mut Vec<String>,
) -> Result<Vec<SequenceStatus>, AppError> {
    let specs: [(&'static str, &'static str, &'static str); 3] = [
        ("user", "uid", r#"SELECT MAX(uid)::bigint FROM "user""#),
        ("family", "id", "SELECT MAX(id)::bigint FROM family"),
        ("person", "id", "SELECT MAX(id)::bigint FROM person"),
    ];
    let mut results = Vec::with_capacity(3);
    for (table, column, max_sql) in specs {
        let max_id: Option<i64> = sqlx::query_scalar(max_sql).fetch_one(target_pool).await?;
        let qualified = if table == "user" {
            r#""user""#.to_string()
        } else {
            table.to_string()
        };
        let seq_name: String = sqlx::query_scalar("SELECT pg_get_serial_sequence($1, $2)")
            .bind(&qualified)
            .bind(column)
            .fetch_one(target_pool)
            .await?;
        let row = sqlx::query(&format!("SELECT last_value, is_called FROM {seq_name}"))
            .fetch_one(target_pool)
            .await?;
        let last_value: i64 = row.get("last_value");
        let is_called: bool = row.get("is_called");
        let ok = match max_id {
            Some(m) => last_value >= m && is_called,
            None => last_value >= 1,
        };
        if !ok {
            diagnostics.push(format!(
                "Sequence untuk {table}.{column} belum tersinkron (max_id={max_id:?}, last_value={last_value}, is_called={is_called})."
            ));
        }
        results.push(SequenceStatus {
            table,
            column,
            max_id,
            sequence_last_value: last_value,
            is_called,
            ok,
        });
    }
    Ok(results)
}

fn empty_rw_map() -> BTreeMap<String, i64> {
    (1..=12).map(|rw| (format!("{rw:02}"), 0i64)).collect()
}

fn sub_years(date: NaiveDate, years: u32) -> NaiveDate {
    crate::repository::report_repo::sub_years(date, years)
}

async fn reconcile_reports_and_dashboard(
    dataset: &NormalizedDataset,
    target_pool: &PgPool,
    reference_date: NaiveDate,
    diagnostics: &mut Vec<String>,
) -> Result<(Vec<ReportReconciliation>, bool, bool), AppError> {
    let report_repo = ReportRepo::new(target_pool.clone());
    let params = NormalizedReportParams {
        page: 1,
        page_size: 1,
        offset: 0,
        search: None,
        sort_by: String::new(),
        sort_asc: true,
        reference_date,
        rw_filter: None,
        rt_filter: None,
        kb_filter: None,
    };

    let mut members_by_kk: HashMap<&str, Vec<&CleanPerson>> = HashMap::new();
    let mut fam_rw_by_kk: HashMap<&str, &str> = HashMap::new();
    for f in &dataset.families {
        fam_rw_by_kk.insert(f.kk.as_str(), f.rw.as_str());
    }
    for p in &dataset.persons {
        members_by_kk.entry(p.family_id.as_str()).or_default().push(p);
    }

    let toddler_lower = sub_years(reference_date, 5);
    let youth_upper = sub_years(reference_date, 10);
    let youth_lower = sub_years(reference_date, 25);
    let wus_upper = sub_years(reference_date, 15);
    let wus_lower = sub_years(reference_date, 50);
    let elderly_upper = sub_years(reference_date, 60);

    let is_toddler = |p: &CleanPerson| p.dob > toddler_lower && p.dob <= reference_date;
    let is_youth = |p: &CleanPerson| {
        p.menikah == "Belum Menikah" && p.dob <= youth_upper && p.dob > youth_lower
    };
    let is_wus = |p: &CleanPerson| {
        p.gender == "Perempuan" && p.dob <= wus_upper && p.dob > wus_lower
    };
    let is_pus_wife = |p: &CleanPerson| {
        p.status == "Istri" && p.dob <= wus_upper && p.dob > wus_lower
    };
    let is_elderly = |p: &CleanPerson| p.dob <= elderly_upper;

    let mut reconciliations = Vec::with_capacity(13);
    let mut all_reports_match = true;

    let family_kinds = [
        FamilyReportKind::AllData,
        FamilyReportKind::Pus,
        FamilyReportKind::IbuHamil,
        FamilyReportKind::Balita,
        FamilyReportKind::Remaja,
        FamilyReportKind::Lansia,
        FamilyReportKind::KelompokKb,
        FamilyReportKind::KeluargaDisabilitas,
        FamilyReportKind::KeluargaPutusSekolah,
    ];

    for kind in family_kinds {
        let mut exp_rw = empty_rw_map();
        let mut exp_kb: BTreeMap<String, i64> = KB_METHODS
            .iter()
            .map(|m| ((*m).to_string(), 0i64))
            .collect();
        let mut exp_tanpa_kb = 0i64;
        let mut exp_total = 0i64;
        let mut exp_filtered = 0i64;

        for f in &dataset.families {
            let mems = members_by_kk.get(f.kk.as_str()).map(Vec::as_slice).unwrap_or(&[]);
            match kind {
                FamilyReportKind::AllData => {
                    if !mems.is_empty() {
                        exp_filtered += 1;
                        let cnt = mems.len() as i64;
                        exp_total += cnt;
                        *exp_rw.entry(f.rw.clone()).or_insert(0) += cnt;
                    }
                }
                FamilyReportKind::Pus => {
                    if mems.iter().any(|p| is_pus_wife(p)) {
                        exp_filtered += 1;
                        exp_total += 1;
                        *exp_rw.entry(f.rw.clone()).or_insert(0) += 1;
                    }
                }
                FamilyReportKind::IbuHamil => {
                    if f.status_hamil {
                        exp_filtered += 1;
                        exp_total += 1;
                        *exp_rw.entry(f.rw.clone()).or_insert(0) += 1;
                    }
                }
                FamilyReportKind::Balita => {
                    if mems.iter().any(|p| is_toddler(p)) {
                        exp_filtered += 1;
                        exp_total += 1;
                        *exp_rw.entry(f.rw.clone()).or_insert(0) += 1;
                    }
                }
                FamilyReportKind::Remaja => {
                    if mems.iter().any(|p| is_youth(p)) {
                        exp_filtered += 1;
                        exp_total += 1;
                        *exp_rw.entry(f.rw.clone()).or_insert(0) += 1;
                    }
                }
                FamilyReportKind::Lansia => {
                    if mems.iter().any(|p| is_elderly(p)) {
                        exp_filtered += 1;
                        exp_total += 1;
                        *exp_rw.entry(f.rw.clone()).or_insert(0) += 1;
                    }
                }
                FamilyReportKind::KelompokKb => {
                    exp_filtered += 1;
                    exp_total += 1;
                    if f.kb == KB_NONE {
                        exp_tanpa_kb += 1;
                    } else {
                        *exp_kb.entry(f.kb.clone()).or_insert(0) += 1;
                    }
                }
                FamilyReportKind::KeluargaDisabilitas => {
                    if f.disability {
                        exp_filtered += 1;
                        exp_total += 1;
                        *exp_rw.entry(f.rw.clone()).or_insert(0) += 1;
                    }
                }
                FamilyReportKind::KeluargaPutusSekolah => {
                    if f.putus_sekolah {
                        exp_filtered += 1;
                        exp_total += 1;
                        *exp_rw.entry(f.rw.clone()).or_insert(0) += 1;
                    }
                }
            }
        }

        let (actual_filtered_opt, _, summary_opt) = report_repo
            .query_family_report(kind, None, &params, true, false)
            .await?;
        let actual_filtered = actual_filtered_opt.unwrap_or(-1);
        let summary = summary_opt.ok_or_else(|| AppError::Internal("missing summary".to_string()))?;

        let mut mismatch = None;
        if actual_filtered != exp_filtered || summary.total != exp_total {
            mismatch = Some(format!(
                "total/filtered sumber({exp_total}/{exp_filtered}) != target({}/{actual_filtered})",
                summary.total
            ));
        } else if kind == FamilyReportKind::KelompokKb {
            if summary.per_kb.as_ref() != Some(&exp_kb) || summary.tanpa_kb != Some(exp_tanpa_kb) {
                mismatch = Some("rincian per_kb atau tanpa_kb tidak cocok".to_string());
            }
        } else if summary.per_rw.as_ref() != Some(&exp_rw) {
            mismatch = Some("rincian per_rw tidak cocok".to_string());
        }

        let matched = mismatch.is_none();
        if !matched {
            all_reports_match = false;
            diagnostics.push(format!(
                "Laporan {} tidak cocok: {}",
                kind.cache_name(),
                mismatch.as_deref().unwrap_or("")
            ));
        }

        reconciliations.push(ReportReconciliation {
            report: kind.cache_name(),
            unit: if kind == FamilyReportKind::AllData {
                "orang"
            } else {
                "kk"
            },
            expected_total: exp_total,
            actual_total: summary.total,
            expected_filtered_total: exp_filtered,
            actual_filtered_total: actual_filtered,
            matched,
            mismatch_detail: mismatch,
        });
    }

    let person_kinds = [
        PersonReportKind::Balita,
        PersonReportKind::Remaja,
        PersonReportKind::UsiaSubur,
        PersonReportKind::Lansia,
    ];

    for kind in person_kinds {
        let mut exp_rw = empty_rw_map();
        let mut exp_total = 0i64;
        for p in &dataset.persons {
            let include = match kind {
                PersonReportKind::Balita => is_toddler(p),
                PersonReportKind::Remaja => is_youth(p),
                PersonReportKind::UsiaSubur => is_wus(p),
                PersonReportKind::Lansia => is_elderly(p),
            };
            if include {
                exp_total += 1;
                if let Some(rw) = fam_rw_by_kk.get(p.family_id.as_str()) {
                    *exp_rw.entry((*rw).to_string()).or_insert(0) += 1;
                }
            }
        }

        let (actual_filtered_opt, _, summary_opt) = report_repo
            .query_person_report(kind, None, &params, true)
            .await?;
        let actual_filtered = actual_filtered_opt.unwrap_or(-1);
        let summary = summary_opt.ok_or_else(|| AppError::Internal("missing summary".to_string()))?;

        let mut mismatch = None;
        if actual_filtered != exp_total || summary.total != exp_total {
            mismatch = Some(format!(
                "total sumber({exp_total}) != target({}/{actual_filtered})",
                summary.total
            ));
        } else if summary.per_rw.as_ref() != Some(&exp_rw) {
            mismatch = Some("rincian per_rw tidak cocok".to_string());
        }

        let matched = mismatch.is_none();
        if !matched {
            all_reports_match = false;
            diagnostics.push(format!(
                "Laporan {} tidak cocok: {}",
                kind.cache_name(),
                mismatch.as_deref().unwrap_or("")
            ));
        }

        reconciliations.push(ReportReconciliation {
            report: kind.cache_name(),
            unit: "orang",
            expected_total: exp_total,
            actual_total: summary.total,
            expected_filtered_total: exp_total,
            actual_filtered_total: actual_filtered,
            matched,
            mismatch_detail: mismatch,
        });
    }

    let (dash_totals, dash_per_rw) = report_repo.dashboard_summary(None, reference_date).await?;
    let exp_hh_with_members = dataset
        .families
        .iter()
        .filter(|f| members_by_kk.contains_key(f.kk.as_str()))
        .count() as i64;
    let exp_persons = dataset.persons.len() as i64;
    let exp_pregnant = dataset.families.iter().filter(|f| f.status_hamil).count() as i64;
    let exp_disability = dataset.families.iter().filter(|f| f.disability).count() as i64;
    let exp_dropout = dataset.families.iter().filter(|f| f.putus_sekolah).count() as i64;
    let exp_toddlers = dataset.persons.iter().filter(|p| is_toddler(p)).count() as i64;
    let exp_youth = dataset.persons.iter().filter(|p| is_youth(p)).count() as i64;
    let exp_wus = dataset.persons.iter().filter(|p| is_wus(p)).count() as i64;
    let exp_elderly = dataset.persons.iter().filter(|p| is_elderly(p)).count() as i64;

    let mut per_rw_ok = true;
    for rw_num in 1..=12 {
        let rw_key = format!("{rw_num:02}");
        let exp_rw_hh = dataset
            .families
            .iter()
            .filter(|f| f.rw == rw_key && members_by_kk.contains_key(f.kk.as_str()))
            .count() as i64;
        let exp_rw_p = dataset
            .persons
            .iter()
            .filter(|p| fam_rw_by_kk.get(p.family_id.as_str()) == Some(&rw_key.as_str()))
            .count() as i64;
        let Some(actual) = dash_per_rw.get(&rw_key) else {
            per_rw_ok = false;
            break;
        };
        if actual.households_with_members != exp_rw_hh || actual.persons != exp_rw_p {
            per_rw_ok = false;
            break;
        }
    }

    let dashboard_summary_matches = dash_totals.households_with_members == exp_hh_with_members
        && dash_totals.persons == exp_persons
        && dash_totals.pregnant_households == exp_pregnant
        && dash_totals.disability_households == exp_disability
        && dash_totals.dropout_households == exp_dropout
        && dash_totals.toddlers == exp_toddlers
        && dash_totals.unmarried_youth == exp_youth
        && dash_totals.women_15_49 == exp_wus
        && dash_totals.elderly == exp_elderly
        && per_rw_ok;

    if !dashboard_summary_matches {
        diagnostics.push("Agregat dashboard_summary tidak cocok dengan dataset sumber yang telah dinormalisasi.".to_string());
    }

    Ok((reconciliations, all_reports_match, dashboard_summary_matches))
}
