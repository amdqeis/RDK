use std::collections::BTreeMap;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FamilyReportKind {
    AllData,
    Pus,
    IbuHamil,
    Balita,
    Remaja,
    Lansia,
    KelompokKb,
    KeluargaDisabilitas,
    KeluargaPutusSekolah,
}

impl FamilyReportKind {
    pub fn cache_name(self) -> &'static str {
        match self {
            Self::AllData => "all-data",
            Self::Pus => "pus",
            Self::IbuHamil => "ibu-hamil",
            Self::Balita => "balita",
            Self::Remaja => "remaja",
            Self::Lansia => "lansia",
            Self::KelompokKb => "kelompok-kb",
            Self::KeluargaDisabilitas => "keluarga-disabilitas",
            Self::KeluargaPutusSekolah => "keluarga-putus-sekolah",
        }
    }

    pub fn uses_reference_date(self) -> bool {
        matches!(self, Self::Pus | Self::Balita | Self::Remaja | Self::Lansia)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportTarget {
    Family(FamilyReportKind),
    Person(PersonReportKind),
}

impl ReportTarget {
    pub fn parse_slug(raw: &str) -> Option<Self> {
        let slug = raw.strip_suffix(".xlsx").unwrap_or(raw);
        match slug {
            "all-data" => Some(Self::Family(FamilyReportKind::AllData)),
            "pus" => Some(Self::Family(FamilyReportKind::Pus)),
            "ibu-hamil" => Some(Self::Family(FamilyReportKind::IbuHamil)),
            "balita" => Some(Self::Family(FamilyReportKind::Balita)),
            "remaja" => Some(Self::Family(FamilyReportKind::Remaja)),
            "lansia" => Some(Self::Family(FamilyReportKind::Lansia)),
            "kelompok-kb" => Some(Self::Family(FamilyReportKind::KelompokKb)),
            "keluarga-disabilitas" => Some(Self::Family(FamilyReportKind::KeluargaDisabilitas)),
            "keluarga-putus-sekolah" => Some(Self::Family(FamilyReportKind::KeluargaPutusSekolah)),
            "kelompok-balita" => Some(Self::Person(PersonReportKind::Balita)),
            "kelompok-remaja" => Some(Self::Person(PersonReportKind::Remaja)),
            "kelompok-usia-subur" => Some(Self::Person(PersonReportKind::UsiaSubur)),
            "kelompok-usia-lansia" => Some(Self::Person(PersonReportKind::Lansia)),
            _ => None,
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Family(kind) => kind.cache_name(),
            Self::Person(kind) => kind.cache_name(),
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Family(FamilyReportKind::AllData) => "Semua Data",
            Self::Family(FamilyReportKind::Pus) => "Keluarga Pasangan Usia Subur (PUS)",
            Self::Family(FamilyReportKind::IbuHamil) => "Keluarga dengan Ibu Hamil",
            Self::Family(FamilyReportKind::Balita) => "Keluarga dengan Balita",
            Self::Family(FamilyReportKind::Remaja) => "Keluarga dengan Remaja",
            Self::Family(FamilyReportKind::Lansia) => "Keluarga dengan Lansia",
            Self::Family(FamilyReportKind::KelompokKb) => "Kelompok KB",
            Self::Family(FamilyReportKind::KeluargaDisabilitas) => "Keluarga dengan Disabilitas",
            Self::Family(FamilyReportKind::KeluargaPutusSekolah) => {
                "Keluarga dengan Status Putus Sekolah"
            }
            Self::Person(PersonReportKind::Balita) => "Kelompok Balita",
            Self::Person(PersonReportKind::Remaja) => "Kelompok Remaja",
            Self::Person(PersonReportKind::UsiaSubur) => "Kelompok Wanita Usia Subur",
            Self::Person(PersonReportKind::Lansia) => "Kelompok Lansia",
        }
    }

    pub fn uses_reference_date(self) -> bool {
        match self {
            Self::Family(kind) => kind.uses_reference_date(),
            Self::Person(_) => true,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportQuery {
    pub format: Option<String>,
    pub search: Option<String>,
    pub sort_by: Option<String>,
    pub sort_dir: Option<String>,
    pub reference_date: Option<String>,
    pub rw: Option<String>,
    pub rt: Option<String>,
    pub kb: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DashboardQuery {
    pub reference_date: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DashboardTotals {
    pub households_with_members: i64,
    pub persons: i64,
    pub pregnant_households: i64,
    pub disability_households: i64,
    pub dropout_households: i64,
    pub toddlers: i64,
    pub unmarried_youth: i64,
    pub women_15_49: i64,
    pub elderly: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DashboardRwCounts {
    pub households_with_members: i64,
    pub persons: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DashboardSummary {
    pub scope: String,
    pub reference_date: NaiveDate,
    pub totals: DashboardTotals,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub per_rw: Option<BTreeMap<String, DashboardRwCounts>>,
}

#[derive(Debug, Clone)]
pub struct ExportFamilyRow {
    pub kk: String,
    pub head: String,
    pub rt: String,
    pub rw: String,
    pub address: String,
    pub kb: String,
    pub status_hamil: bool,
    pub disability: bool,
    pub putus_sekolah: bool,
    pub member_count: i64,
}

#[derive(Debug, Clone)]
pub struct ExportMemberRow {
    pub kk: String,
    pub rt: String,
    pub rw: String,
    pub name: String,
    pub nik: String,
    pub dob: NaiveDate,
    pub gender: String,
    pub status: String,
    pub menikah: String,
    pub pendidikan: String,
    pub disability: String,
    pub pekerjaan: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonReportKind {
    Balita,
    Remaja,
    UsiaSubur,
    Lansia,
}

impl PersonReportKind {
    pub fn cache_name(self) -> &'static str {
        match self {
            Self::Balita => "kelompok-balita",
            Self::Remaja => "kelompok-remaja",
            Self::UsiaSubur => "kelompok-usia-subur",
            Self::Lansia => "kelompok-usia-lansia",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportQuery {
    #[serde(default = "default_page")]
    pub page: i64,
    #[serde(default = "default_page_size")]
    pub page_size: i64,
    pub search: Option<String>,
    pub sort_by: Option<String>,
    pub sort_dir: Option<String>,
    pub reference_date: Option<String>,
    pub rw: Option<String>,
    pub rt: Option<String>,
    pub kb: Option<String>,
}

fn default_page() -> i64 {
    1
}

fn default_page_size() -> i64 {
    10
}

#[derive(Debug, Clone)]
pub struct NormalizedReportParams {
    pub page: i64,
    pub page_size: i64,
    pub offset: i64,
    pub search: Option<String>,
    pub sort_by: String,
    pub sort_asc: bool,
    pub reference_date: NaiveDate,
    pub rw_filter: Option<String>,
    pub rt_filter: Option<String>,
    pub kb_filter: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportSummary {
    pub unit: String,
    pub total: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub per_rw: Option<BTreeMap<String, i64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub per_kb: Option<BTreeMap<String, i64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tanpa_kb: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FamilyMemberSummary {
    pub id: i32,
    pub name: String,
    pub status: String,
    pub dob: NaiveDate,
    pub gender: String,
    pub disability: String,
    pub pendidikan: String,
    pub menikah: String,
    pub pekerjaan: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct FamilyReportItem {
    pub id: i32,
    pub kk: String,
    pub head: String,
    pub rt: String,
    pub rw: String,
    pub kb: String,
    pub status_hamil: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub members: Option<Vec<FamilyMemberSummary>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PersonReportItem {
    pub id: i32,
    pub name: String,
    pub dob: NaiveDate,
    pub gender: String,
    pub disability: String,
    pub pendidikan: String,
    pub status: String,
    pub menikah: String,
    pub rw: String,
    pub rt: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReportResponse<T> {
    pub report: &'static str,
    pub scope: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference_date: Option<NaiveDate>,
    pub page: i64,
    pub page_size: i64,
    pub filtered_total: i64,
    pub summary: ReportSummary,
    pub cache_hit: bool,
    pub data: Vec<T>,
}
