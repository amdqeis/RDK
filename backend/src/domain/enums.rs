use crate::error::AppError;

pub const KB_METHODS: [&str; 8] = [
    "KB tradisional",
    "Kondom",
    "Pil",
    "Suntik",
    "Implan",
    "IUD",
    "MOW",
    "MOP",
];
pub const KB_NONE: &str = "Tidak Menggunakan";

pub fn validate_16_digits(raw: &str, label: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.len() != 16 || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return Err(AppError::BadRequest(format!(
            "{label} harus terdiri dari 16 digit angka."
        )));
    }
    Ok(trimmed.to_string())
}

pub fn normalize_rw(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    let num: u8 = trimmed
        .parse()
        .map_err(|_| AppError::BadRequest("RW harus berupa angka 01 sampai 12.".to_string()))?;
    if !(1..=12).contains(&num) {
        return Err(AppError::BadRequest(
            "RW harus berupa angka 01 sampai 12.".to_string(),
        ));
    }
    Ok(format!("{num:02}"))
}

pub fn normalize_rt(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 5 || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return Err(AppError::BadRequest(
            "RT harus berupa angka 1 sampai 5 digit.".to_string(),
        ));
    }
    if trimmed.len() == 1 {
        Ok(format!("0{trimmed}"))
    } else {
        Ok(trimmed.to_string())
    }
}

pub fn normalize_gender(raw: &str) -> Result<&'static str, AppError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "laki-laki" | "laki laki" | "laki" | "l" => Ok("Laki-laki"),
        "perempuan" | "p" => Ok("Perempuan"),
        _ => Err(AppError::BadRequest(format!(
            "Jenis kelamin tidak valid: '{}'.",
            raw.trim()
        ))),
    }
}

pub fn normalize_disability(raw: &str) -> Result<&'static str, AppError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "tidak" => Ok("Tidak"),
        "netra" | "disabilitas netra" => Ok("Disabilitas Netra"),
        "rungu" | "disabilitas rungu" => Ok("Disabilitas Rungu"),
        "wicara" | "disabilitas wicara" => Ok("Disabilitas Wicara"),
        "daksa" | "disabilitas daksa" => Ok("Disabilitas Daksa"),
        "intelektual" | "disabilitas intelektual" => Ok("Disabilitas Intelektual"),
        "psikososial" | "disabilitas psikososial" => Ok("Disabilitas Psikososial"),
        "ganda" | "disabilitas ganda" => Ok("Disabilitas Ganda"),
        _ => Err(AppError::BadRequest(format!(
            "Status disabilitas tidak valid: '{}'.",
            raw.trim()
        ))),
    }
}

pub fn normalize_pendidikan(raw: &str) -> Result<&'static str, AppError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "belum sekolah" => Ok("Belum Sekolah"),
        "putus sekolah" | "tidak sekolah" => Ok("Putus Sekolah"),
        "sd" => Ok("SD"),
        "smp" => Ok("SMP"),
        "sma" | "slta" => Ok("SMA"),
        "s1" | "d4" => Ok("S1"),
        "s2" => Ok("S2"),
        "s3" => Ok("S3"),
        _ => Err(AppError::BadRequest(format!(
            "Pendidikan terakhir tidak valid: '{}'.",
            raw.trim()
        ))),
    }
}

pub fn normalize_status_hubungan(raw: &str) -> Result<&'static str, AppError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "kepala keluarga" => Ok("Kepala Keluarga"),
        "istri" => Ok("Istri"),
        "anak" => Ok("Anak"),
        "ayah" => Ok("Ayah"),
        "ibu" => Ok("Ibu"),
        "kakek" => Ok("Kakek"),
        "nenek" => Ok("Nenek"),
        "keponakan" => Ok("Keponakan"),
        "cucu" => Ok("Cucu"),
        "lainnya" => Ok("Lainnya"),
        _ => Err(AppError::BadRequest(format!(
            "Hubungan dengan kepala keluarga tidak valid: '{}'.",
            raw.trim()
        ))),
    }
}

pub fn normalize_menikah(raw: &str) -> Result<&'static str, AppError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "belum menikah" => Ok("Belum Menikah"),
        "menikah" => Ok("Menikah"),
        "cerai" => Ok("Cerai"),
        _ => Err(AppError::BadRequest(format!(
            "Status menikah tidak valid: '{}'.",
            raw.trim()
        ))),
    }
}

pub fn normalize_pekerjaan(raw: &str) -> Result<&'static str, AppError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "belum bekerja" => Ok("Belum bekerja"),
        "buruh harian lepas" => Ok("Buruh harian lepas"),
        "pedagang" => Ok("Pedagang"),
        "wiraswasta" => Ok("Wiraswasta"),
        "pegawai swasta/honorer" | "pegawai swasta" | "honorer" => Ok("Pegawai swasta/honorer"),
        "pns/bumn" | "pns" | "bumn" => Ok("PNS/BUMN"),
        "tni/polri" | "tni" | "polri" => Ok("TNI/Polri"),
        "pensiunan" => Ok("Pensiunan"),
        "mengurus rumah tangga" | "irt" => Ok("Mengurus rumah tangga"),
        _ => Err(AppError::BadRequest(format!(
            "Jenis pekerjaan tidak valid: '{}'.",
            raw.trim()
        ))),
    }
}

pub fn normalize_kb(raw: &str) -> Result<&'static str, AppError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "tidak" | "tidak menggunakan" => Ok(KB_NONE),
        "kb tradisional" | "tradisional" => Ok("KB tradisional"),
        "kondom" => Ok("Kondom"),
        "pil" => Ok("Pil"),
        "suntik" => Ok("Suntik"),
        "implan" => Ok("Implan"),
        "iud" | "lud" => Ok("IUD"),
        "mow" => Ok("MOW"),
        "mop" => Ok("MOP"),
        _ => Err(AppError::BadRequest(format!(
            "Metode KB tidak valid: '{}'.",
            raw.trim()
        ))),
    }
}

pub fn parse_bool_hamil(raw: &str) -> Result<bool, AppError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "ya" | "true" | "1" => Ok(true),
        "tidak" | "false" | "0" => Ok(false),
        _ => Err(AppError::BadRequest(format!(
            "Status kehamilan tidak valid: '{}'.",
            raw.trim()
        ))),
    }
}

pub fn compute_family_flags<'a>(
    members: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> (bool, bool) {
    let mut disability = false;
    let mut putus_sekolah = false;
    for (d, p) in members {
        if d != "Tidak" {
            disability = true;
        }
        if p == "Putus Sekolah" {
            putus_sekolah = true;
        }
    }
    (disability, putus_sekolah)
}
