use std::collections::HashSet;
use std::io::{Cursor, Read};
use std::sync::Arc;

use calamine::{Data, Range, Reader, Xlsx, open_workbook_from_rs};
use chrono::NaiveDate;
use tokio::sync::Semaphore;
use zip::ZipArchive;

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
const MAX_XLSX_EXPANDED_BYTES: u64 = 32 * 1024 * 1024;
const MAX_XLSX_ENTRY_BYTES: usize = 8 * 1024 * 1024;
const MAX_XLSX_ENTRIES: usize = 256;

#[derive(Clone)]
pub struct FamilyService {
    repo: FamilyRepo,
    redis: RedisCache,
    upload_max_bytes: usize,
    import_permits: Arc<Semaphore>,
}

impl FamilyService {
    pub fn new(repo: FamilyRepo, redis: RedisCache, upload_max_bytes: usize) -> Self {
        Self {
            repo,
            redis,
            upload_max_bytes,
            import_permits: Arc::new(Semaphore::new(1)),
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
            let validated = validate_member(&kk, member, None, &label)?;
            if validated.status == "Kepala Keluarga" || validated.status == "Istri" {
                return Err(AppError::BadRequest(
                    "Status Kepala Keluarga dan Istri hanya boleh ditetapkan pada kolom khusus.".to_string(),
                ));
            }
            members.push(validated);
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
        ensure_rw_record_access(actor, &family.rw, "Data keluarga tidak ditemukan.")?;
        let members = self.repo.find_persons_by_family_kk(&family.kk).await?;
        Ok(FamilyDetail { family, members })
    }

    pub async fn add_person(
        &self,
        actor: &AuthSession,
        family_id: i32,
        req: UpdatePersonRequest,
    ) -> Result<PersonRow, AppError> {
        let mut tx = self.repo.begin_tx().await?;
        let family = self.repo.lock_family_for_member_insert_tx(&mut tx, family_id).await?
            .ok_or_else(|| AppError::NotFound("Data keluarga tidak ditemukan.".to_string()))?;
        ensure_rw_record_access(actor, &family.rw, "Data keluarga tidak ditemukan.")?;
        let (count, head_count, wife_count) = self.repo.member_status_counts_tx(&mut tx, &family.kk).await?;
        if count >= 12 {
            return Err(AppError::BadRequest("Keluarga sudah mencapai batas 12 anggota.".to_string()));
        }
        let status = normalize_status_hubungan(&req.status)?.to_string();
        if head_count == 0 && status != "Kepala Keluarga" {
            return Err(AppError::Conflict("Tambahkan Kepala Keluarga terlebih dahulu untuk menjaga invariant KK.".to_string()));
        }
        let additional_count = count - head_count - wife_count;
        if status != "Kepala Keluarga" && status != "Istri" && additional_count >= MAX_ADDITIONAL_MEMBERS as i64 {
            return Err(AppError::BadRequest(format!("Maksimal {MAX_ADDITIONAL_MEMBERS} anggota tambahan per KK.")));
        }
        if status == "Kepala Keluarga" && head_count > 0 {
            return Err(AppError::Conflict("KK ini sudah memiliki Kepala Keluarga.".to_string()));
        }
        if status == "Istri" && wife_count > 0 {
            return Err(AppError::Conflict("KK ini sudah memiliki anggota berstatus Istri.".to_string()));
        }
        let member = validate_member(&family.kk, MemberInput {
            name: req.name, nik: req.nik, dob: req.dob, gender: req.gender,
            disability: req.disability, pendidikan: req.pendidikan, status: Some(status),
            menikah: req.menikah, pekerjaan: req.pekerjaan,
        }, None, "Anggota")?;
        let mut inserted = self.repo.insert_persons(&mut tx, &[member]).await?;
        let person = inserted.pop().ok_or_else(|| AppError::Internal("Anggota tidak berhasil disimpan.".to_string()))?;
        self.repo.recompute_family_flags(&mut tx, &family.kk).await?;
        tx.commit().await?;
        self.redis.invalidate_rw_cache(&family.rw).await;
        Ok(person)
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
        ensure_rw_record_access(actor, &existing.rw, "Data keluarga tidak ditemukan.")?;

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
        ensure_rw_record_access(actor, &existing.rw, "Data keluarga tidak ditemukan.")?;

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
        ensure_rw_record_access(actor, &rw, "Data anggota tidak ditemukan.")?;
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
        let (initial, rw) = self
            .repo
            .find_person_by_id_with_rw_tx(&mut tx, id)
            .await?
            .ok_or_else(|| AppError::NotFound("Data anggota tidak ditemukan.".to_string()))?;
        ensure_rw_record_access(actor, &rw, "Data anggota tidak ditemukan.")?;
        self.repo
            .lock_family_by_kk_tx(&mut tx, &initial.family_id)
            .await?
            .ok_or_else(|| AppError::NotFound("Data keluarga tidak ditemukan.".to_string()))?;
        let (existing, rw) = self
            .repo
            .find_person_by_id_with_rw_tx(&mut tx, id)
            .await?
            .ok_or_else(|| AppError::NotFound("Data anggota tidak ditemukan.".to_string()))?;
        ensure_rw_record_access(actor, &rw, "Data anggota tidak ditemukan.")?;
        let (member_count, head_count, wife_count) = self
            .repo
            .member_status_counts_tx(&mut tx, &existing.family_id)
            .await?;
        let was_reserved = existing.status == "Kepala Keluarga" || existing.status == "Istri";
        let becomes_reserved = status == "Kepala Keluarga" || status == "Istri";
        if status == "Kepala Keluarga" && existing.status != status && head_count > 0 {
            return Err(AppError::Conflict("KK ini sudah memiliki Kepala Keluarga.".to_string()));
        }
        if status == "Istri" && existing.status != status && wife_count > 0 {
            return Err(AppError::Conflict("KK ini sudah memiliki anggota berstatus Istri.".to_string()));
        }
        if existing.status == "Kepala Keluarga" && status != existing.status && head_count <= 1 {
            return Err(AppError::Conflict("Keluarga harus tetap memiliki Kepala Keluarga.".to_string()));
        }
        let additional_count = member_count - head_count - wife_count
            + i64::from(was_reserved && !becomes_reserved)
            - i64::from(!was_reserved && becomes_reserved);
        if additional_count > MAX_ADDITIONAL_MEMBERS as i64 {
            return Err(AppError::BadRequest(format!("Maksimal {MAX_ADDITIONAL_MEMBERS} anggota tambahan per KK.")));
        }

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
        let (initial, rw) = self
            .repo
            .find_person_by_id_with_rw_tx(&mut tx, id)
            .await?
            .ok_or_else(|| AppError::NotFound("Data anggota tidak ditemukan.".to_string()))?;
        ensure_rw_record_access(actor, &rw, "Data anggota tidak ditemukan.")?;
        self.repo
            .lock_family_by_kk_tx(&mut tx, &initial.family_id)
            .await?
            .ok_or_else(|| AppError::NotFound("Data keluarga tidak ditemukan.".to_string()))?;
        let (existing, rw) = self
            .repo
            .find_person_by_id_with_rw_tx(&mut tx, id)
            .await?
            .ok_or_else(|| AppError::NotFound("Data anggota tidak ditemukan.".to_string()))?;
        ensure_rw_record_access(actor, &rw, "Data anggota tidak ditemukan.")?;
        let (member_count, head_count, _) = self
            .repo
            .member_status_counts_tx(&mut tx, &existing.family_id)
            .await?;
        if existing.status == "Kepala Keluarga" && head_count <= 1 && member_count > 1 {
            return Err(AppError::Conflict("Tidak dapat menghapus satu-satunya Kepala Keluarga selama anggota lain masih terdaftar.".to_string()));
        }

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
        if lower.ends_with(".xls") {
            return Err(AppError::BadRequest(
                "Berkas .xls belum dapat diproses dengan batas aman; konversi ke .xlsx.".to_string(),
            ));
        }
        if !lower.ends_with(".xlsx") {
            return Err(AppError::BadRequest(
                "Berkas harus berformat .xlsx.".to_string(),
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

        let is_zip_container = bytes.starts_with(b"PK\x03\x04");
        if !is_zip_container {
            return Err(AppError::BadRequest(
                "Format isi berkas tidak sesuai dengan ekstensi Excel.".to_string(),
            ));
        }
        let permit = self
            .import_permits
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| AppError::Internal("Import limiter is closed.".to_string()))?;
        let (new_family, members) =
            tokio::task::spawn_blocking(move || {
                let _permit = permit;
                parse_excel_workbook(bytes)
            })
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

fn ensure_rw_record_access(
    actor: &AuthSession,
    rw: &str,
    not_found_message: &str,
) -> Result<(), AppError> {
    if actor.role.can_access_rw(rw) {
        Ok(())
    } else {
        Err(AppError::NotFound(not_found_message.to_string()))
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
            return Err(AppError::BadRequest(
                "NIK ganda dalam satu keluarga.".to_string(),
            ));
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
        "{label} tidak valid. Gunakan format YYYY-MM-DD."
    )))
}

fn preflight_xlsx(bytes: &[u8]) -> Result<String, AppError> {
    let invalid = || {
        AppError::BadRequest(
            "Struktur XLSX tidak valid atau melebihi batas pemrosesan.".to_string(),
        )
    };
    let entry_count = validate_zip_directory(bytes)?;
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|_| invalid())?;
    if archive.len() != entry_count {
        return Err(invalid());
    }

    let mut expanded_total = 0usize;
    let mut buffer = [0u8; 8 * 1024];
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|_| invalid())?;
        if entry.encrypted() || entry.size() > MAX_XLSX_ENTRY_BYTES as u64 {
            return Err(invalid());
        }
        let mut entry_bytes = 0usize;
        loop {
            let read = entry.read(&mut buffer).map_err(|_| invalid())?;
            if read == 0 {
                break;
            }
            entry_bytes = entry_bytes.checked_add(read).ok_or_else(invalid)?;
            expanded_total = expanded_total.checked_add(read).ok_or_else(invalid)?;
            if entry_bytes > MAX_XLSX_ENTRY_BYTES
                || expanded_total > MAX_XLSX_EXPANDED_BYTES as usize
            {
                return Err(invalid());
            }
        }
    }

    let root_relationships = read_zip_entry(&mut archive, "_rels/.rels", &mut expanded_total)?;
    let workbook_target = find_relationship_target(
        &root_relationships,
        "officeDocument",
        None,
    )?;
    let workbook_path = resolve_part_path("", &workbook_target)?;
    let (workbook_folder, workbook_name) = workbook_path
        .rsplit_once('/')
        .map(|(folder, name)| (format!("{folder}/"), name))
        .unwrap_or_else(|| (String::new(), workbook_path.as_str()));
    let workbook_xml = read_zip_entry(&mut archive, &workbook_path, &mut expanded_total)?;
    let relationship_path = format!("{workbook_folder}_rels/{workbook_name}.rels");
    let relationship_xml = read_zip_entry(&mut archive, &relationship_path, &mut expanded_total)?;
    let (sheet_name, relationship_id) = first_workbook_sheet(&workbook_xml)?;
    let worksheet_target = find_relationship_target(
        &relationship_xml,
        "worksheet",
        Some(&relationship_id),
    )?;
    let worksheet_path = resolve_part_path(&workbook_folder, &worksheet_target)?;
    let worksheet_xml = read_zip_entry(&mut archive, &worksheet_path, &mut expanded_total)?;
    preflight_sheet_xml(&worksheet_xml)?;

    // The workbook reader follows sheet relationships in workbook.xml order.
    // Keep the name live here to ensure a valid first sheet was resolved.
    if sheet_name.is_empty() {
        return Err(invalid());
    }
    Ok(sheet_name)
}

fn validate_zip_directory(bytes: &[u8]) -> Result<usize, AppError> {
    const EOCD_SIGNATURE: &[u8; 4] = b"PK\x05\x06";
    const CENTRAL_SIGNATURE: &[u8; 4] = b"PK\x01\x02";
    const LOCAL_SIGNATURE: &[u8; 4] = b"PK\x03\x04";
    const ZIP64_EOCD_LOCATOR_SIGNATURE: &[u8; 4] = b"PK\x06\x07";
    let invalid = || {
        AppError::BadRequest(
            "Struktur XLSX tidak valid atau melebihi batas pemrosesan.".to_string(),
        )
    };
    let search_start = bytes.len().saturating_sub(65_557);
    let eocd = (search_start..bytes.len().saturating_sub(3))
        .rev()
        .find(|&offset| {
            bytes.get(offset..offset + 4) == Some(EOCD_SIGNATURE.as_slice())
                && read_u16(bytes, offset + 20)
                    .and_then(|comment| offset.checked_add(22 + usize::from(comment)))
                    == Some(bytes.len())
        })
        .ok_or_else(invalid)?;
    let disk_number = read_u16(bytes, eocd + 4).ok_or_else(invalid)?;
    let central_disk = read_u16(bytes, eocd + 6).ok_or_else(invalid)?;
    let disk_entries = read_u16(bytes, eocd + 8).ok_or_else(invalid)?;
    let total_entries = read_u16(bytes, eocd + 10).ok_or_else(invalid)?;
    let central_size = read_u32(bytes, eocd + 12).ok_or_else(invalid)?;
    let central_offset = read_u32(bytes, eocd + 16).ok_or_else(invalid)?;
    if disk_number != 0
        || central_disk != 0
        || disk_entries != total_entries
        || total_entries == 0
        || total_entries as usize > MAX_XLSX_ENTRIES
        || total_entries == u16::MAX
        || central_size == u32::MAX
        || central_offset == u32::MAX
        || eocd >= 20
            && bytes.get(eocd - 20..eocd - 16)
                == Some(ZIP64_EOCD_LOCATOR_SIGNATURE.as_slice())
    {
        return Err(invalid());
    }
    let central_start = usize::try_from(central_offset).map_err(|_| invalid())?;
    let central_end = central_start
        .checked_add(usize::try_from(central_size).map_err(|_| invalid())?)
        .ok_or_else(invalid)?;
    if central_start > central_end || central_end != eocd {
        return Err(invalid());
    }

    let mut cursor = central_start;
    let mut names = HashSet::with_capacity(total_entries as usize);
    let mut local_ranges = Vec::with_capacity(total_entries as usize);
    for _ in 0..total_entries {
        if bytes.get(cursor..cursor + 4) != Some(CENTRAL_SIGNATURE.as_slice()) {
            return Err(invalid());
        }
        let flags = read_u16(bytes, cursor + 8).ok_or_else(invalid)?;
        let method = read_u16(bytes, cursor + 10).ok_or_else(invalid)?;
        let crc32 = read_u32(bytes, cursor + 16).ok_or_else(invalid)?;
        let compressed_size = read_u32(bytes, cursor + 20).ok_or_else(invalid)?;
        let expanded_size = read_u32(bytes, cursor + 24).ok_or_else(invalid)?;
        let name_length = usize::from(read_u16(bytes, cursor + 28).ok_or_else(invalid)?);
        let extra_length = usize::from(read_u16(bytes, cursor + 30).ok_or_else(invalid)?);
        let comment_length = usize::from(read_u16(bytes, cursor + 32).ok_or_else(invalid)?);
        let start_disk = read_u16(bytes, cursor + 34).ok_or_else(invalid)?;
        let local_offset = read_u32(bytes, cursor + 42).ok_or_else(invalid)?;
        let record_end = cursor
            .checked_add(46)
            .and_then(|value| value.checked_add(name_length))
            .and_then(|value| value.checked_add(extra_length))
            .and_then(|value| value.checked_add(comment_length))
            .ok_or_else(invalid)?;
        if record_end > central_end
            || start_disk != 0
            || local_offset == u32::MAX
            || compressed_size == u32::MAX
            || expanded_size == u32::MAX
            || flags & (1 | 0x40) != 0
            || !matches!(method, 0 | 8)
        {
            return Err(invalid());
        }
        let name_start = cursor + 46;
        let name = bytes.get(name_start..name_start + name_length).ok_or_else(invalid)?;
        if !is_safe_zip_entry_name(name) {
            return Err(invalid());
        }
        if !names.insert(normalize_zip_path(name)) {
            return Err(invalid());
        }
        let central_extra_start = name_start.checked_add(name_length).ok_or_else(invalid)?;
        validate_extra_fields(bytes, central_extra_start, extra_length)?;

        let local_start = usize::try_from(local_offset).map_err(|_| invalid())?;
        if local_start >= central_start
            || bytes.get(local_start..local_start + 4) != Some(LOCAL_SIGNATURE.as_slice())
        {
            return Err(invalid());
        }
        let local_flags = read_u16(bytes, local_start + 6).ok_or_else(invalid)?;
        let local_method = read_u16(bytes, local_start + 8).ok_or_else(invalid)?;
        let local_crc32 = read_u32(bytes, local_start + 14).ok_or_else(invalid)?;
        let local_name_len = usize::from(read_u16(bytes, local_start + 26).ok_or_else(invalid)?);
        let local_extra_len = usize::from(read_u16(bytes, local_start + 28).ok_or_else(invalid)?);
        let local_name_start = local_start.checked_add(30).ok_or_else(invalid)?;
        let local_extra_start = local_name_start
            .checked_add(local_name_len)
            .ok_or_else(invalid)?;
        validate_extra_fields(bytes, local_extra_start, local_extra_len)?;
        let data_start = local_name_start
            .checked_add(local_name_len)
            .and_then(|value| value.checked_add(local_extra_len))
            .ok_or_else(invalid)?;
        let data_end = data_start
            .checked_add(usize::try_from(compressed_size).map_err(|_| invalid())?)
            .ok_or_else(invalid)?;
        let expanded_end = if flags & 0x08 != 0 {
            let descriptor_start = if bytes.get(data_end..data_end + 4) == Some(&b"PK\x07\x08"[..]) {
                data_end.checked_add(4).ok_or_else(invalid)?
            } else {
                data_end
            };
            let descriptor_crc = read_u32(bytes, descriptor_start).ok_or_else(invalid)?;
            let descriptor_compressed = read_u32(bytes, descriptor_start + 4).ok_or_else(invalid)?;
            let descriptor_expanded = read_u32(bytes, descriptor_start + 8).ok_or_else(invalid)?;
            if descriptor_crc != crc32
                || descriptor_compressed != compressed_size
                || descriptor_expanded != expanded_size
            {
                return Err(invalid());
            }
            descriptor_start.checked_add(12).ok_or_else(invalid)?
        } else {
            let local_compressed = read_u32(bytes, local_start + 18).ok_or_else(invalid)?;
            let local_expanded = read_u32(bytes, local_start + 22).ok_or_else(invalid)?;
            if local_crc32 != crc32
                || local_compressed != compressed_size
                || local_expanded != expanded_size
            {
                return Err(invalid());
            }
            data_end
        };
        if local_flags != flags
            || local_method != method
            || bytes.get(local_name_start..local_name_start + local_name_len) != Some(name)
            || expanded_end > central_start
        {
            return Err(invalid());
        }
        local_ranges.push((local_start, expanded_end));
        cursor = record_end;
    }
    if cursor != central_end {
        return Err(invalid());
    }
    local_ranges.sort_unstable_by_key(|(start, _)| *start);
    if local_ranges
        .windows(2)
        .any(|ranges| ranges[0].1 > ranges[1].0)
    {
        return Err(invalid());
    }
    Ok(total_entries as usize)
}

fn is_safe_zip_entry_name(name: &[u8]) -> bool {
    if name.is_empty()
        || !name.is_ascii()
        || name.contains(&0)
        || name.contains(&b'\\')
        || name.contains(&b':')
        || name.starts_with(b"/")
    {
        return false;
    }
    let mut parts = name.split(|byte| *byte == b'/').peekable();
    while let Some(part) = parts.next() {
        let last = parts.peek().is_none();
        if part == b"." || part == b".." || part.is_empty() && !last {
            return false;
        }
    }
    true
}

fn validate_extra_fields(bytes: &[u8], start: usize, length: usize) -> Result<(), AppError> {
    let invalid = || {
        AppError::BadRequest(
            "Struktur XLSX tidak valid atau melebihi batas pemrosesan.".to_string(),
        )
    };
    let end = start.checked_add(length).ok_or_else(invalid)?;
    if end > bytes.len() {
        return Err(invalid());
    }
    let mut cursor = start;
    while cursor < end {
        let field_id = read_u16(bytes, cursor).ok_or_else(invalid)?;
        let field_len = usize::from(read_u16(bytes, cursor + 2).ok_or_else(invalid)?);
        let field_end = cursor
            .checked_add(4)
            .and_then(|value| value.checked_add(field_len))
            .ok_or_else(invalid)?;
        if field_end > end || field_id == 0x0001 {
            return Err(invalid());
        }
        cursor = field_end;
    }
    Ok(())
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(offset..offset.checked_add(2)?)?.try_into().ok()?))
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(offset..offset.checked_add(4)?)?.try_into().ok()?))
}

fn read_zip_entry(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    path: &str,
    expanded_total: &mut usize,
) -> Result<Vec<u8>, AppError> {
    let invalid = || {
        AppError::BadRequest(
            "Struktur XLSX tidak valid atau melebihi batas pemrosesan.".to_string(),
        )
    };
    let normalized_path = normalize_zip_path(path.as_bytes());
    let index = archive
        .file_names_raw()
        .enumerate()
        .find_map(|(index, name)| (normalize_zip_path(name) == normalized_path).then_some(index))
        .ok_or_else(invalid)?;
    let entry = archive.by_index(index).map_err(|_| invalid())?;
    if entry.encrypted() || entry.size() > MAX_XLSX_ENTRY_BYTES as u64 {
        return Err(invalid());
    }
    let remaining_total = (MAX_XLSX_EXPANDED_BYTES as usize).saturating_sub(*expanded_total);
    let output_limit = MAX_XLSX_ENTRY_BYTES.min(remaining_total);
    let mut output = Vec::with_capacity((entry.size() as usize).min(output_limit));
    entry.take(output_limit as u64 + 1).read_to_end(&mut output).map_err(|_| invalid())?;
    if output.len() > output_limit {
        return Err(invalid());
    }
    *expanded_total = expanded_total.checked_add(output.len()).ok_or_else(invalid)?;
    Ok(output)
}

fn first_workbook_sheet(xml_bytes: &[u8]) -> Result<(String, String), AppError> {
    let invalid = || {
        AppError::BadRequest(
            "Struktur XLSX tidak valid atau melebihi batas pemrosesan.".to_string(),
        )
    };
    let xml = std::str::from_utf8(xml_bytes).map_err(|_| invalid())?;
    let mut first = None;
    visit_xml_tags(xml, |tag| {
        if xml_tag_name(tag) == "sheet" && first.is_none() {
            first = Some((
                xml_attribute_owned(tag, "name").ok_or_else(invalid)?,
                xml_attribute_owned(tag, "id").ok_or_else(invalid)?,
            ));
        }
        Ok(())
    })?;
    first.ok_or_else(invalid)
}

fn find_relationship_target(
    xml_bytes: &[u8],
    relationship_type: &str,
    relationship_id: Option<&str>,
) -> Result<String, AppError> {
    let invalid = || {
        AppError::BadRequest(
            "Struktur XLSX tidak valid atau melebihi batas pemrosesan.".to_string(),
        )
    };
    let xml = std::str::from_utf8(xml_bytes).map_err(|_| invalid())?;
    let mut target = None;
    visit_xml_tags(xml, |tag| {
        if xml_tag_name(tag) != "Relationship" {
            return Ok(());
        }
        let relation_type = xml_attribute_owned(tag, "Type").ok_or_else(invalid)?;
        let candidate_id = xml_attribute_owned(tag, "Id");
        if let Some(expected_id) = relationship_id {
            if candidate_id.as_deref() == Some(expected_id) {
                target = Some((xml_attribute_owned(tag, "Target").ok_or_else(invalid)?, relation_type));
            }
        } else if relation_type.ends_with(&format!("/relationships/{relationship_type}")) {
            if target.is_some() {
                return Err(invalid());
            }
            target = Some((xml_attribute_owned(tag, "Target").ok_or_else(invalid)?, relation_type));
        }
        Ok(())
    })?;
    let (target, actual_type) = target.ok_or_else(invalid)?;
    if !actual_type.ends_with(&format!("/relationships/{relationship_type}")) {
        return Err(invalid());
    }
    Ok(target)
}



fn xml_tag_name(tag: &str) -> &str {
    tag.trim_start()
        .split(|character: char| character.is_whitespace() || character == '/')
        .next()
        .unwrap_or_default()
        .rsplit(':')
        .next()
        .unwrap_or_default()
}

fn visit_xml_tags(
    xml: &str,
    mut visit: impl FnMut(&str) -> Result<(), AppError>,
) -> Result<(), AppError> {
    let invalid = || {
        AppError::BadRequest(
            "Struktur XLSX tidak valid atau melebihi batas pemrosesan.".to_string(),
        )
    };
    let mut cursor = 0;
    while let Some(relative_start) = xml[cursor..].find('<') {
        let start = cursor + relative_start;
        if xml[start..].starts_with("<!--") {
            cursor = start
                + xml[start + 4..]
                    .find("-->")
                    .map(|end| end + 7)
                    .ok_or_else(invalid)?;
            continue;
        }
        if xml[start..].starts_with("<![CDATA[") {
            cursor = start
                + xml[start + 9..]
                    .find("]]>")
                    .map(|end| end + 12)
                    .ok_or_else(invalid)?;
            continue;
        }
        let mut quote = None;
        let mut end = None;
        for (relative_end, character) in xml[start + 1..].char_indices() {
            match (quote, character) {
                (Some(current), value) if current == value => quote = None,
                (None, '\'' | '"') => quote = Some(character),
                (None, '>') => {
                    end = Some(start + 1 + relative_end);
                    break;
                }
                _ => {}
            }
        }
        let end = end.ok_or_else(invalid)?;
        let tag = &xml[start + 1..end];
        let trimmed = tag.trim_start();
        if !trimmed.starts_with(['/', '!', '?']) {
            visit(tag)?;
        }
        cursor = end + 1;
    }
    Ok(())
}

fn preflight_sheet_xml(xml_bytes: &[u8]) -> Result<usize, AppError> {
    const MAX_SHEET_ROWS: usize = 1_024;
    const MAX_SHEET_COLUMNS: usize = 16;
    const MAX_SHEET_CELLS: usize = MAX_SHEET_ROWS * MAX_SHEET_COLUMNS;
    let invalid = || {
        AppError::BadRequest(
            "Struktur XLSX tidak valid atau melebihi batas dimensi pemrosesan.".to_string(),
        )
    };
    let xml = std::str::from_utf8(xml_bytes).map_err(|_| invalid())?;
    let mut cell_count = 0usize;
    let mut current_row = 0usize;
    let mut current_col = 0usize;
    visit_xml_tags(xml, |tag| {
        match xml_tag_name(tag) {
            "dimension" => {
                let reference = xml_attribute(tag, "ref").ok_or_else(invalid)?;
                let mut parts = reference.split(':');
                let (start_column, start_row) = parse_cell_reference(parts.next().ok_or_else(invalid)?)
                    .ok_or_else(invalid)?;
                let (end_column, end_row) = match parts.next() {
                    Some(cell) => parse_cell_reference(cell).ok_or_else(invalid)?,
                    None => (start_column, start_row),
                };
                if parts.next().is_some()
                    || start_row > end_row
                    || start_column > end_column
                    || end_row > MAX_SHEET_ROWS
                    || end_column > MAX_SHEET_COLUMNS
                {
                    return Err(invalid());
                }
            }
            "row" => {
                let row = match xml_attribute(tag, "r") {
                    Some(raw) => raw.parse::<usize>().ok().ok_or_else(invalid)?,
                    None => current_row.checked_add(1).ok_or_else(invalid)?,
                };
                if row == 0 || row > MAX_SHEET_ROWS {
                    return Err(invalid());
                }
                current_row = row;
                current_col = 0;
            }
            "c" => {
                let (column, row) = match xml_attribute(tag, "r") {
                    Some(reference) => parse_cell_reference(reference).ok_or_else(invalid)?,
                    None => {
                        if current_row == 0 {
                            return Err(invalid());
                        }
                        let next_col = current_col.checked_add(1).ok_or_else(invalid)?;
                        (next_col, current_row)
                    }
                };
                if row > MAX_SHEET_ROWS || column > MAX_SHEET_COLUMNS {
                    return Err(invalid());
                }
                current_col = column;
                cell_count = cell_count.checked_add(1).ok_or_else(invalid)?;
                if cell_count > MAX_SHEET_CELLS {
                    return Err(invalid());
                }
            }
            _ => {}
        }
        Ok(())
    })?;
    Ok(cell_count)
}

fn xml_attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let bytes = tag.as_bytes();
    let mut cursor = 0;
    while cursor < bytes.len() {
        while cursor < bytes.len() && (bytes[cursor].is_ascii_whitespace() || bytes[cursor] == b'/') {
            cursor += 1;
        }
        let key_start = cursor;
        while cursor < bytes.len() && !bytes[cursor].is_ascii_whitespace() && bytes[cursor] != b'=' {
            cursor += 1;
        }
        if key_start == cursor {
            cursor += 1;
            continue;
        }
        let key = &tag[key_start..cursor];
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor >= bytes.len() || bytes[cursor] != b'=' {
            continue;
        }
        cursor += 1;
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        let quote = *bytes.get(cursor)?;
        if quote != b'\'' && quote != b'"' {
            return None;
        }
        cursor += 1;
        let value_start = cursor;
        while cursor < bytes.len() && bytes[cursor] != quote {
            cursor += 1;
        }
        let value_end = cursor;
        if cursor >= bytes.len() {
            return None;
        }
        cursor += 1;
        if key.rsplit(':').next() == Some(name) {
            return Some(&tag[value_start..value_end]);
        }
    }
    None
}

fn xml_attribute_owned(tag: &str, name: &str) -> Option<String> {
    decode_xml_attribute(xml_attribute(tag, name)?)
}

fn decode_xml_attribute(raw: &str) -> Option<String> {
    let mut decoded = String::with_capacity(raw.len());
    let mut cursor = 0;
    while let Some(relative_ampersand) = raw[cursor..].find('&') {
        let ampersand = cursor + relative_ampersand;
        decoded.push_str(&raw[cursor..ampersand]);
        let semicolon = raw[ampersand + 1..].find(';')? + ampersand + 1;
        let entity = &raw[ampersand + 1..semicolon];
        let character = match entity {
            "amp" => '&',
            "apos" => '\'',
            "gt" => '>',
            "lt" => '<',
            "quot" => '"',
            value if value.starts_with("#x") || value.starts_with("#X") => {
                char::from_u32(u32::from_str_radix(&value[2..], 16).ok()?)?
            }
            value if value.starts_with('#') => char::from_u32(value[1..].parse().ok()?)?,
            _ => return None,
        };
        decoded.push(character);
        cursor = semicolon + 1;
    }
    decoded.push_str(&raw[cursor..]);
    Some(decoded)
}


fn resolve_part_path(base: &str, target: &str) -> Result<String, AppError> {
    let invalid = || {
        AppError::BadRequest(
            "Struktur XLSX tidak valid atau melebihi batas pemrosesan.".to_string(),
        )
    };
    if target.is_empty() || target.contains(['?', '#']) {
        return Err(invalid());
    }
    let path = target
        .strip_prefix('/')
        .map(str::to_string)
        .unwrap_or_else(|| format!("{base}{target}"));
    let path = path.replace('\\', "/");
    if path.starts_with('/') || path.split('/').any(|part| part.is_empty() || part == "." || part == "..") {
        return Err(invalid());
    }
    Ok(path)
}

fn normalize_zip_path(path: &[u8]) -> Vec<u8> {
    path.iter()
        .map(|byte| match byte {
            b'\\' => b'/',
            _ => byte.to_ascii_lowercase(),
        })
        .collect()
}

fn parse_cell_reference(raw: &str) -> Option<(usize, usize)> {
    let split = raw.find(|character: char| character.is_ascii_digit())?;
    let (column, row) = raw.split_at(split);
    if column.is_empty() || row.is_empty() || !column.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    let column_number = column.bytes().try_fold(0usize, |value, byte| {
        value
            .checked_mul(26)?
            .checked_add(usize::from(byte.to_ascii_uppercase() - b'A' + 1))
    })?;
    let row_number = row.parse::<usize>().ok()?;
    if row_number == 0 {
        return None;
    }
    Some((column_number, row_number))
}

fn parse_excel_workbook(bytes: Vec<u8>) -> Result<(NewFamily, Vec<NewPerson>), AppError> {
    let expected_first_sheet = preflight_xlsx(&bytes)?;
    let mut workbook = open_workbook_from_rs::<Xlsx<_>, _>(Cursor::new(bytes))
        .map_err(|_| AppError::BadRequest("Gagal membaca berkas Excel.".to_string()))?;

    let first_sheet = workbook
        .sheet_names()
        .first()
        .cloned()
        .ok_or_else(|| AppError::BadRequest("Berkas Excel tidak memiliki lembar kerja.".to_string()))?;
    if first_sheet != expected_first_sheet {
        return Err(AppError::BadRequest(
            "Struktur XLSX tidak valid atau melebihi batas pemrosesan.".to_string(),
        ));
    }

    let mut cell_reader = workbook
        .worksheet_cells_reader(&first_sheet)
        .map_err(|_| AppError::BadRequest("Gagal membaca lembar kerja Excel.".to_string()))?;
    let dimensions = cell_reader.dimensions();
    if dimensions.start.0 > dimensions.end.0
        || dimensions.start.1 > dimensions.end.1
        || dimensions.end.0 >= 1_024
        || dimensions.end.1 >= 16
        || dimensions.len() > 1_024 * 16
    {
        return Err(AppError::BadRequest(
            "Struktur XLSX tidak valid atau melebihi batas dimensi pemrosesan.".to_string(),
        ));
    }
    let mut actual_cell_count = 0usize;
    while let Some(cell) = cell_reader
        .next_cell()
        .map_err(|_| AppError::BadRequest("Gagal membaca lembar kerja Excel.".to_string()))?
    {
        let (row, column) = cell.get_position();
        if row >= 1_024 || column >= 16 {
            return Err(AppError::BadRequest(
                "Struktur XLSX tidak valid atau melebihi batas dimensi pemrosesan.".to_string(),
            ));
        }
        actual_cell_count = actual_cell_count
            .checked_add(1)
            .ok_or_else(|| AppError::BadRequest("Struktur XLSX tidak valid atau melebihi batas dimensi pemrosesan.".to_string()))?;
        if actual_cell_count > 1_024 * 16 {
            return Err(AppError::BadRequest(
                "Struktur XLSX tidak valid atau melebihi batas dimensi pemrosesan.".to_string(),
            ));
        }
    }
    drop(cell_reader);

    let range = workbook
        .worksheet_range(&first_sheet)
        .map_err(|_| AppError::BadRequest("Gagal membaca lembar kerja Excel.".to_string()))?;
    if let (Some((start_row, start_column)), Some((end_row, end_column))) =
        (range.start(), range.end())
        && (start_row > end_row
            || start_column > end_column
            || end_row >= 1_024
            || end_column >= 16
            || range.used_cells().count() > 1_024 * 16)
    {
        return Err(AppError::BadRequest(
            "Struktur XLSX tidak valid atau melebihi batas dimensi pemrosesan.".to_string(),
        ));
    }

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
    let kk_raw = required_text_identifier(&range, 4, "D5 (No KK)")?;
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
            if member.status == "Kepala Keluarga" || member.status == "Istri" {
                return Err(AppError::BadRequest(format!("{label}: status Kepala Keluarga dan Istri hanya boleh ditetapkan pada blok khusus.")));
            }
            members.push(member);
        }
    }

    let first_unsupported_row = 23 + (MAX_ADDITIONAL_MEMBERS as u32) * 9;
    if let Some((_, last_row)) = range.end() {
        for row in first_unsupported_row..=last_row {
            match range.get_value((row, 3)) {
                None | Some(Data::Empty) => {}
                Some(Data::String(value)) if value.trim().is_empty() => {}
                Some(Data::Error(_)) => {
                    return Err(AppError::BadRequest(format!(
                        "Sel D{} pada blok di luar kapasitas berisi nilai Excel yang tidak valid.",
                        row + 1
                    )));
                }
                Some(_) => {
                    return Err(AppError::BadRequest(format!(
                        "Sel D{} berisi data anggota di luar kapasitas {MAX_ADDITIONAL_MEMBERS}; hapus blok tambahan tersebut atau gunakan maksimal {MAX_ADDITIONAL_MEMBERS} anggota tambahan.",
                        row + 1
                    )));
                }
            }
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
    let nik_cell = start_row + 1;
    let nik = match values[1] {
        Some(Data::String(value)) => value.trim().to_string(),
        Some(Data::Int(_) | Data::Float(_)) => {
            return Err(AppError::BadRequest(format!(
                "Sel D{} (NIK pada {label}) harus berupa teks agar 16 digit tetap utuh; format sel sebagai Text lalu isi ulang.",
                nik_cell + 1
            )));
        }
        _ => data_to_text(values[1]).unwrap_or_default(),
    };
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

fn required_text_identifier(
    range: &Range<Data>,
    row: u32,
    label: &str,
) -> Result<String, AppError> {
    match range.get_value((row, 3)) {
        Some(Data::String(value)) if !value.trim().is_empty() => Ok(value.trim().to_string()),
        Some(Data::Int(_) | Data::Float(_)) => Err(AppError::BadRequest(format!(
            "Sel {label} harus berupa teks agar 16 digit dan nol awal tetap utuh; format sel sebagai Text lalu isi ulang."
        ))),
        _ => Err(AppError::BadRequest(format!("Sel {label} wajib diisi sebagai teks."))),
    }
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
