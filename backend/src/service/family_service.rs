use std::collections::HashSet;
use std::io::Cursor;

use calamine::{Data, Range, Reader, open_workbook_auto_from_rs};
use chrono::NaiveDate;

use crate::domain::auth::AuthSession;
use crate::domain::enums::{
    compute_family_flags, normalize_disability, normalize_gender, normalize_kb, normalize_menikah,
    normalize_pekerjaan, normalize_pendidikan, normalize_rt, normalize_rw,
    normalize_status_hubungan, parse_bool_hamil, validate_16_digits,
};
use crate::domain::family::{
    CreateFamilyRequest, FamilyDetail, FamilyRow, ImportFamilyPreview, ImportPreviewResponse,
    MemberInput, NewFamily, NewPerson, PersonRow, UpdateFamilyFields, UpdateFamilyRequest,
    UpdatePersonFields, UpdatePersonRequest,
};
use crate::error::AppError;
use crate::repository::family_repo::FamilyRepo;
use crate::repository::redis::RedisCache;

const MAX_ADDITIONAL_MEMBERS: usize = 10;

#[derive(Clone)]
pub struct FamilyService {
    repo: FamilyRepo,
    redis: RedisCache,
    upload_max_bytes: usize,
}

impl FamilyService {
    pub fn new(repo: FamilyRepo, redis: RedisCache, upload_max_bytes: usize) -> Self {
        Self {
            repo,
            redis,
            upload_max_bytes,
        }
    }

    pub async fn create_family_manual(
        &self,
        actor: &AuthSession,
        req: CreateFamilyRequest,
    ) -> Result<FamilyDetail, AppError> {
        if req.members.len() > MAX_ADDITIONAL_MEMBERS {
            return Err(AppError::BadRequest(format!(
                "Maksimal {MAX_ADDITIONAL_MEMBERS} anggota tambahan per KK."
            )));
        }

        let rw = normalize_rw(&req.rw)?;
        ensure_rw_access(actor, &rw)?;

        let rt = normalize_rt(&req.rt)?;
        let kk = validate_16_digits(&req.kk, "Nomor KK")?;
        let kb = normalize_kb(&req.kb)?.to_string();
        let address = req.address.trim().to_string();
        if address.chars().count() > 200 {
            return Err(AppError::BadRequest(
                "Alamat maksimal 200 karakter.".to_string(),
            ));
        }

        let mut members = Vec::with_capacity(2 + req.members.len());
        members.push(validate_member(
            &kk,
            req.kepala,
            Some("Kepala Keluarga"),
            "Kepala Keluarga",
        )?);

        if let Some(istri) = req.istri {
            members.push(validate_member(&kk, istri, Some("Istri"), "Istri")?);
        }

        for (idx, member) in req.members.into_iter().enumerate() {
            let label = format!("Anggota tambahan ke-{}", idx + 1);
            members.push(validate_member(&kk, member, None, &label)?);
        }

        ensure_unique_niks(&members)?;

        let (disability, putus_sekolah) = compute_family_flags(
            members
                .iter()
                .map(|m| (m.disability.as_str(), m.pendidikan.as_str())),
        );

        let new_family = NewFamily {
            kk,
            address,
            rt,
            rw,
            kb,
            status_hamil: req.status_hamil,
            disability,
            putus_sekolah,
        };

        let mut tx = self.repo.begin_tx().await?;
        let family = self.repo.insert_family(&mut tx, &new_family).await?;
        let saved_members = self.repo.insert_persons(&mut tx, &members).await?;
        tx.commit().await?;

        self.redis.invalidate_rw_cache(&family.rw).await;

        Ok(FamilyDetail {
            family,
            members: saved_members,
        })
    }

    pub async fn get_family_detail(
        &self,
        actor: &AuthSession,
        id: i32,
    ) -> Result<FamilyDetail, AppError> {
        let family = self
            .repo
            .find_family_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("Data keluarga tidak ditemukan.".to_string()))?;
        ensure_rw_access(actor, &family.rw)?;
        let members = self.repo.find_persons_by_family_kk(&family.kk).await?;
        Ok(FamilyDetail { family, members })
    }

    pub async fn update_family(
        &self,
        actor: &AuthSession,
        id: i32,
        req: UpdateFamilyRequest,
    ) -> Result<FamilyRow, AppError> {
        let rt = normalize_rt(&req.rt)?;
        let kb = normalize_kb(&req.kb)?.to_string();
        let address = req.address.trim().to_string();
        if address.chars().count() > 200 {
            return Err(AppError::BadRequest(
                "Alamat maksimal 200 karakter.".to_string(),
            ));
        }

        let mut tx = self.repo.begin_tx().await?;
        let existing = self
            .repo
            .find_family_by_id_tx(&mut tx, id)
            .await?
            .ok_or_else(|| AppError::NotFound("Data keluarga tidak ditemukan.".to_string()))?;
        ensure_rw_access(actor, &existing.rw)?;

        let updated = self
            .repo
            .update_family(
                &mut tx,
                id,
                &UpdateFamilyFields {
                    rt,
                    address,
                    kb,
                    status_hamil: req.status_hamil,
                },
            )
            .await?
            .ok_or_else(|| AppError::NotFound("Data keluarga tidak ditemukan.".to_string()))?;

        tx.commit().await?;
        self.redis.invalidate_rw_cache(&updated.rw).await;
        Ok(updated)
    }

    pub async fn delete_family(&self, actor: &AuthSession, id: i32) -> Result<(), AppError> {
        let mut tx = self.repo.begin_tx().await?;
        let existing = self
            .repo
            .find_family_by_id_tx(&mut tx, id)
            .await?
            .ok_or_else(|| AppError::NotFound("Data keluarga tidak ditemukan.".to_string()))?;
        ensure_rw_access(actor, &existing.rw)?;

        let deleted_rw = self
            .repo
            .delete_family(&mut tx, id)
            .await?
            .ok_or_else(|| AppError::NotFound("Data keluarga tidak ditemukan.".to_string()))?;
        tx.commit().await?;

        self.redis.invalidate_rw_cache(&deleted_rw).await;
        Ok(())
    }

    pub async fn get_person(&self, actor: &AuthSession, id: i32) -> Result<PersonRow, AppError> {
        let (person, rw) = self
            .repo
            .find_person_by_id_with_rw(id)
            .await?
            .ok_or_else(|| AppError::NotFound("Data anggota tidak ditemukan.".to_string()))?;
        ensure_rw_access(actor, &rw)?;
        Ok(person)
    }

    pub async fn update_person(
        &self,
        actor: &AuthSession,
        id: i32,
        req: UpdatePersonRequest,
    ) -> Result<PersonRow, AppError> {
        let name = req.name.trim().to_string();
        if name.is_empty() || name.len() > 100 {
            return Err(AppError::BadRequest(
                "Nama anggota wajib diisi (maksimal 100 karakter).".to_string(),
            ));
        }
        let nik = validate_16_digits(&req.nik, "NIK")?;
        let dob = parse_date_string(&req.dob, "Tanggal lahir")?;
        let gender = normalize_gender(&req.gender)?.to_string();
        let disability = normalize_disability(&req.disability)?.to_string();
        let pendidikan = normalize_pendidikan(&req.pendidikan)?.to_string();
        let status = normalize_status_hubungan(&req.status)?.to_string();
        let menikah = normalize_menikah(&req.menikah)?.to_string();
        let pekerjaan = normalize_pekerjaan(&req.pekerjaan)?.to_string();

        let mut tx = self.repo.begin_tx().await?;
        let (existing, rw) = self
            .repo
            .find_person_by_id_with_rw_tx(&mut tx, id)
            .await?
            .ok_or_else(|| AppError::NotFound("Data anggota tidak ditemukan.".to_string()))?;
        ensure_rw_access(actor, &rw)?;

        let updated = self
            .repo
            .update_person(
                &mut tx,
                id,
                &UpdatePersonFields {
                    name,
                    nik,
                    dob,
                    gender,
                    disability,
                    pendidikan,
                    status,
                    menikah,
                    pekerjaan,
                },
            )
            .await?
            .ok_or_else(|| AppError::NotFound("Data anggota tidak ditemukan.".to_string()))?;

        self.repo
            .recompute_family_flags(&mut tx, &existing.family_id)
            .await?;
        tx.commit().await?;

        self.redis.invalidate_rw_cache(&rw).await;
        Ok(updated)
    }

    pub async fn delete_person(&self, actor: &AuthSession, id: i32) -> Result<(), AppError> {
        let mut tx = self.repo.begin_tx().await?;
        let (_, rw) = self
            .repo
            .find_person_by_id_with_rw_tx(&mut tx, id)
            .await?
            .ok_or_else(|| AppError::NotFound("Data anggota tidak ditemukan.".to_string()))?;
        ensure_rw_access(actor, &rw)?;

        let family_kk = self
            .repo
            .delete_person(&mut tx, id)
            .await?
            .ok_or_else(|| AppError::NotFound("Data anggota tidak ditemukan.".to_string()))?;
        self.repo
            .recompute_family_flags(&mut tx, &family_kk)
            .await?;
        tx.commit().await?;

        self.redis.invalidate_rw_cache(&rw).await;
        Ok(())
    }

    pub async fn import_excel(
        &self,
        actor: &AuthSession,
        filename: &str,
        bytes: Vec<u8>,
        dry_run: bool,
    ) -> Result<ImportPreviewResponse, AppError> {
        let lower = filename.to_ascii_lowercase();
        if !lower.ends_with(".xlsx") && !lower.ends_with(".xls") {
            return Err(AppError::BadRequest(
                "Berkas harus berformat .xlsx atau .xls.".to_string(),
            ));
        }
        if bytes.is_empty() {
            return Err(AppError::BadRequest("Berkas Excel kosong.".to_string()));
        }
        if bytes.len() > self.upload_max_bytes {
            return Err(AppError::BadRequest(format!(
                "Ukuran berkas melebihi batas {} byte.",
                self.upload_max_bytes
            )));
        }

        let (new_family, members) =
            tokio::task::spawn_blocking(move || parse_excel_workbook(bytes))
                .await
                .map_err(|err| AppError::Internal(err.to_string()))??;

        ensure_rw_access(actor, &new_family.rw)?;
        ensure_unique_niks(&members)?;

        let preview = ImportFamilyPreview {
            kk: new_family.kk.clone(),
            rw: new_family.rw.clone(),
            rt: new_family.rt.clone(),
            address: new_family.address.clone(),
            kb: new_family.kb.clone(),
            status_hamil: new_family.status_hamil,
            disability: new_family.disability,
            putus_sekolah: new_family.putus_sekolah,
        };

        if dry_run {
            return Ok(ImportPreviewResponse {
                committed: false,
                member_count: members.len(),
                family: preview,
                members,
            });
        }

        let mut tx = self.repo.begin_tx().await?;
        let saved_family = self.repo.insert_family(&mut tx, &new_family).await?;
        let _ = self.repo.insert_persons(&mut tx, &members).await?;
        tx.commit().await?;

        self.redis.invalidate_rw_cache(&saved_family.rw).await;

        Ok(ImportPreviewResponse {
            committed: true,
            member_count: members.len(),
            family: preview,
            members,
        })
    }
}

fn ensure_rw_access(actor: &AuthSession, rw: &str) -> Result<(), AppError> {
    if actor.role.can_access_rw(rw) {
        Ok(())
    } else {
        Err(AppError::Forbidden(
            "Anda tidak memiliki akses ke wilayah RW tersebut.".to_string(),
        ))
    }
}

fn validate_member(
    kk: &str,
    input: MemberInput,
    forced_status: Option<&str>,
    label: &str,
) -> Result<NewPerson, AppError> {
    let name = input.name.trim().to_string();
    if name.is_empty() || name.len() > 100 {
        return Err(AppError::BadRequest(format!(
            "Nama pada {label} wajib diisi (maksimal 100 karakter)."
        )));
    }
    let nik = validate_16_digits(&input.nik, &format!("NIK pada {label}"))?;
    let dob = parse_date_string(&input.dob, &format!("Tanggal lahir pada {label}"))?;
    let gender = normalize_gender(&input.gender)
        .map_err(|err| AppError::BadRequest(format!("{label}: {err}")))?
        .to_string();
    let disability = normalize_disability(&input.disability)
        .map_err(|err| AppError::BadRequest(format!("{label}: {err}")))?
        .to_string();
    let pendidikan = normalize_pendidikan(&input.pendidikan)
        .map_err(|err| AppError::BadRequest(format!("{label}: {err}")))?
        .to_string();
    let status = match forced_status {
        Some(fixed) => fixed.to_string(),
        None => {
            let raw_status = input.status.as_deref().unwrap_or("");
            normalize_status_hubungan(raw_status)
                .map_err(|err| AppError::BadRequest(format!("{label}: {err}")))?
                .to_string()
        }
    };
    let menikah = normalize_menikah(&input.menikah)
        .map_err(|err| AppError::BadRequest(format!("{label}: {err}")))?
        .to_string();
    let pekerjaan = normalize_pekerjaan(&input.pekerjaan)
        .map_err(|err| AppError::BadRequest(format!("{label}: {err}")))?
        .to_string();

    Ok(NewPerson {
        family_id: kk.to_string(),
        name,
        nik,
        dob,
        gender,
        disability,
        pendidikan,
        status,
        menikah,
        pekerjaan,
    })
}

fn ensure_unique_niks(members: &[NewPerson]) -> Result<(), AppError> {
    let mut seen = HashSet::with_capacity(members.len());
    for member in members {
        if !seen.insert(member.nik.as_str()) {
            return Err(AppError::BadRequest(format!(
                "NIK ganda dalam satu keluarga: {}.",
                member.nik
            )));
        }
    }
    Ok(())
}

fn parse_date_string(raw: &str, label: &str) -> Result<NaiveDate, AppError> {
    let trimmed = raw.trim();
    for fmt in ["%Y-%m-%d", "%d/%m/%Y", "%d-%m-%Y", "%Y/%m/%d"] {
        if let Ok(date) = NaiveDate::parse_from_str(trimmed, fmt) {
            return Ok(date);
        }
    }
    Err(AppError::BadRequest(format!(
        "{label} tidak valid ('{trimmed}'). Gunakan format YYYY-MM-DD."
    )))
}

fn parse_excel_workbook(bytes: Vec<u8>) -> Result<(NewFamily, Vec<NewPerson>), AppError> {
    let mut workbook = open_workbook_auto_from_rs(Cursor::new(bytes))
        .map_err(|err| AppError::BadRequest(format!("Gagal membaca berkas Excel: {err}")))?;

    let first_sheet = workbook
        .sheet_names()
        .first()
        .cloned()
        .ok_or_else(|| AppError::BadRequest("Berkas Excel tidak memiliki lembar kerja.".to_string()))?;

    let range = workbook
        .worksheet_range(&first_sheet)
        .map_err(|err| AppError::BadRequest(format!("Gagal membaca lembar '{first_sheet}': {err}")))?;

    let rw_raw = cell_text(&range, 1).ok_or_else(|| {
        AppError::BadRequest("Sel D2 (RW) wajib diisi.".to_string())
    })?;
    let rt_raw = cell_text(&range, 2).ok_or_else(|| {
        AppError::BadRequest("Sel D3 (RT) wajib diisi.".to_string())
    })?;
    let address = cell_text(&range, 3).unwrap_or_default();
    if address.chars().count() > 200 {
        return Err(AppError::BadRequest(
            "Sel D4 (Alamat) maksimal 200 karakter.".to_string(),
        ));
    }
    let kk_raw = cell_text(&range, 4).ok_or_else(|| {
        AppError::BadRequest("Sel D5 (No KK) wajib diisi.".to_string())
    })?;
    let kb_raw = cell_text(&range, 5).ok_or_else(|| {
        AppError::BadRequest("Sel D6 (Metode KB) wajib diisi.".to_string())
    })?;
    let hamil_raw = cell_text(&range, 6).ok_or_else(|| {
        AppError::BadRequest("Sel D7 (Status Hamil) wajib diisi.".to_string())
    })?;

    let rw = normalize_rw(&rw_raw).map_err(|err| AppError::BadRequest(format!("Sel D2: {err}")))?;
    let rt = normalize_rt(&rt_raw).map_err(|err| AppError::BadRequest(format!("Sel D3: {err}")))?;
    let kk = validate_16_digits(&kk_raw, "Sel D5 (No KK)")?;
    let kb = normalize_kb(&kb_raw)
        .map_err(|err| AppError::BadRequest(format!("Sel D6: {err}")))?
        .to_string();
    let status_hamil = parse_bool_hamil(&hamil_raw)
        .map_err(|err| AppError::BadRequest(format!("Sel D7: {err}")))?;

    let mut members = Vec::new();

    if let Some(kepala) = parse_excel_person_block(&range, &kk, 7, 8, Some("Kepala Keluarga"), "Kepala Keluarga")? {
        members.push(kepala);
    } else {
        return Err(AppError::BadRequest(
            "Blok Kepala Keluarga (D8:D15) wajib diisi.".to_string(),
        ));
    }

    if let Some(istri) = parse_excel_person_block(&range, &kk, 15, 8, Some("Istri"), "Istri")? {
        members.push(istri);
    }

    for idx in 0..MAX_ADDITIONAL_MEMBERS {
        let start_row = 23 + (idx as u32) * 9;
        let label = format!("Anggota tambahan ke-{} (D{}:D{})", idx + 1, start_row + 1, start_row + 9);
        if let Some(member) = parse_excel_person_block(&range, &kk, start_row, 9, None, &label)? {
            members.push(member);
        }
    }

    let (disability, putus_sekolah) = compute_family_flags(
        members
            .iter()
            .map(|m| (m.disability.as_str(), m.pendidikan.as_str())),
    );

    Ok((
        NewFamily {
            kk,
            address,
            rt,
            rw,
            kb,
            status_hamil,
            disability,
            putus_sekolah,
        },
        members,
    ))
}

fn parse_excel_person_block(
    range: &Range<Data>,
    kk: &str,
    start_row: u32,
    len: u32,
    forced_status: Option<&str>,
    label: &str,
) -> Result<Option<NewPerson>, AppError> {
    let mut values: Vec<Option<&Data>> = Vec::with_capacity(len as usize);
    let mut any_filled = false;
    let mut missing_cells = Vec::new();

    for offset in 0..len {
        let row = start_row + offset;
        let cell = range.get_value((row, 3));
        let is_empty = matches!(cell, None | Some(Data::Empty))
            || matches!(cell, Some(Data::String(s)) if s.trim().is_empty());
        if is_empty {
            missing_cells.push(format!("D{}", row + 1));
        } else {
            any_filled = true;
        }
        values.push(cell);
    }

    if !any_filled {
        return Ok(None);
    }
    if !missing_cells.is_empty() {
        return Err(AppError::BadRequest(format!(
            "{label} belum lengkap. Sel kosong: {}.",
            missing_cells.join(", ")
        )));
    }

    let name = data_to_text(values[0]).unwrap_or_default();
    let nik = data_to_text(values[1]).unwrap_or_default();
    let dob = data_to_date(values[2], &format!("D{}", start_row + 3))?;
    let gender = data_to_text(values[3]).unwrap_or_default();
    let disability = data_to_text(values[4]).unwrap_or_default();
    let pendidikan = data_to_text(values[5]).unwrap_or_default();

    let (status, menikah, pekerjaan) = if len == 9 {
        (
            data_to_text(values[6]),
            data_to_text(values[7]).unwrap_or_default(),
            data_to_text(values[8]).unwrap_or_default(),
        )
    } else {
        (
            None,
            data_to_text(values[6]).unwrap_or_default(),
            data_to_text(values[7]).unwrap_or_default(),
        )
    };

    let member = validate_member(
        kk,
        MemberInput {
            name,
            nik,
            dob: dob.format("%Y-%m-%d").to_string(),
            gender,
            disability,
            pendidikan,
            status,
            menikah,
            pekerjaan,
        },
        forced_status,
        label,
    )?;

    Ok(Some(member))
}

fn cell_text(range: &Range<Data>, row: u32) -> Option<String> {
    data_to_text(range.get_value((row, 3))).filter(|s| !s.is_empty())
}

fn data_to_text(cell: Option<&Data>) -> Option<String> {
    match cell? {
        Data::Empty | Data::Error(_) => None,
        Data::String(s) => Some(s.trim().to_string()),
        Data::Int(i) => Some(i.to_string()),
        Data::Float(f) => {
            if f.fract() == 0.0 {
                Some(format!("{f:.0}"))
            } else {
                Some(f.to_string())
            }
        }
        Data::Bool(b) => Some(if *b { "Ya".to_string() } else { "Tidak".to_string() }),
        Data::DateTime(dt) => dt.as_datetime().map(|d| d.date().format("%Y-%m-%d").to_string()),
        Data::DateTimeIso(s) | Data::DurationIso(s) => Some(s.trim().to_string()),
    }
}

fn data_to_date(cell: Option<&Data>, cell_ref: &str) -> Result<NaiveDate, AppError> {
    match cell {
        Some(Data::DateTime(dt)) => dt.as_datetime().map(|d| d.date()).ok_or_else(|| {
            AppError::BadRequest(format!("Sel {cell_ref} (Tanggal lahir) tidak valid."))
        }),
        Some(Data::DateTimeIso(s)) => parse_date_string(s, &format!("Sel {cell_ref}")),
        Some(Data::String(s)) => parse_date_string(s, &format!("Sel {cell_ref}")),
        Some(Data::Float(serial)) => calamine::ExcelDateTime::new(
            *serial,
            calamine::ExcelDateTimeType::DateTime,
            false,
        )
        .as_datetime()
        .map(|d| d.date())
        .ok_or_else(|| AppError::BadRequest(format!("Sel {cell_ref} (Tanggal lahir) tidak valid."))),
        Some(Data::Int(serial)) => calamine::ExcelDateTime::new(
            *serial as f64,
            calamine::ExcelDateTimeType::DateTime,
            false,
        )
        .as_datetime()
        .map(|d| d.date())
        .ok_or_else(|| AppError::BadRequest(format!("Sel {cell_ref} (Tanggal lahir) tidak valid."))),
        _ => Err(AppError::BadRequest(format!(
            "Sel {cell_ref} (Tanggal lahir) tidak valid."
        ))),
    }
}
