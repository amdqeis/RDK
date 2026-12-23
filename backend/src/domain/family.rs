use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
pub struct FamilyRow {
    pub id: i32,
    pub kk: String,
    pub address: String,
    pub rt: String,
    pub rw: String,
    pub kb: String,
    pub status_hamil: bool,
    pub disability: bool,
    pub putus_sekolah: bool,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PersonRow {
    pub id: i32,
    pub family_id: String,
    pub name: String,
    pub nik: String,
    pub dob: NaiveDate,
    pub gender: String,
    pub disability: String,
    pub pendidikan: String,
    pub status: String,
    pub menikah: String,
    pub pekerjaan: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct FamilyDetail {
    pub family: FamilyRow,
    pub members: Vec<PersonRow>,
}

#[derive(Debug, Clone)]
pub struct NewFamily {
    pub kk: String,
    pub address: String,
    pub rt: String,
    pub rw: String,
    pub kb: String,
    pub status_hamil: bool,
    pub disability: bool,
    pub putus_sekolah: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct NewPerson {
    pub family_id: String,
    pub name: String,
    pub nik: String,
    pub dob: NaiveDate,
    pub gender: String,
    pub disability: String,
    pub pendidikan: String,
    pub status: String,
    pub menikah: String,
    pub pekerjaan: String,
}

#[derive(Debug, Clone)]
pub struct UpdateFamilyFields {
    pub rt: String,
    pub address: String,
    pub kb: String,
    pub status_hamil: bool,
}

#[derive(Debug, Clone)]
pub struct UpdatePersonFields {
    pub name: String,
    pub nik: String,
    pub dob: NaiveDate,
    pub gender: String,
    pub disability: String,
    pub pendidikan: String,
    pub status: String,
    pub menikah: String,
    pub pekerjaan: String,
}

#[derive(Debug, Deserialize)]
pub struct MemberInput {
    pub name: String,
    pub nik: String,
    pub dob: String,
    pub gender: String,
    pub disability: String,
    pub pendidikan: String,
    pub status: Option<String>,
    pub menikah: String,
    pub pekerjaan: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateFamilyRequest {
    pub kk: String,
    pub rw: String,
    pub rt: String,
    #[serde(default)]
    pub address: String,
    pub kb: String,
    pub status_hamil: bool,
    pub kepala: MemberInput,
    pub istri: Option<MemberInput>,
    #[serde(default)]
    pub members: Vec<MemberInput>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateFamilyRequest {
    pub rt: String,
    #[serde(default)]
    pub address: String,
    pub kb: String,
    pub status_hamil: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdatePersonRequest {
    pub name: String,
    pub nik: String,
    pub dob: String,
    pub gender: String,
    pub disability: String,
    pub pendidikan: String,
    pub status: String,
    pub menikah: String,
    pub pekerjaan: String,
}

#[derive(Debug, Serialize)]
pub struct ImportFamilyPreview {
    pub kk: String,
    pub rw: String,
    pub rt: String,
    pub address: String,
    pub kb: String,
    pub status_hamil: bool,
    pub disability: bool,
    pub putus_sekolah: bool,
}

#[derive(Debug, Serialize)]
pub struct ImportPreviewResponse {
    pub committed: bool,
    pub member_count: usize,
    pub family: ImportFamilyPreview,
    pub members: Vec<NewPerson>,
}
