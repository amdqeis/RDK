use std::path::PathBuf;

use crate::domain::auth::AuthSession;
use crate::error::AppError;

#[derive(Clone)]
pub struct TemplateService {
    template_dir: PathBuf,
}

impl TemplateService {
    pub fn new(template_dir: PathBuf) -> Self {
        Self { template_dir }
    }

    pub async fn read_template(
        &self,
        actor: &AuthSession,
        filename: &str,
    ) -> Result<(String, Vec<u8>), AppError> {
        let allowed_rw = parse_allowed_template(filename)
            .ok_or_else(|| AppError::NotFound("Templat tidak ditemukan.".to_string()))?;

        match allowed_rw {
            None => {
                if !actor.role.is_admin() {
                    return Err(AppError::Forbidden(
                        "Templat admin hanya dapat diunduh oleh admin atau superadmin."
                            .to_string(),
                    ));
                }
            }
            Some(rw) => {
                if !actor.role.can_access_rw(&rw) {
                    return Err(AppError::Forbidden(
                        "Anda tidak memiliki akses untuk mengunduh templat RW tersebut."
                            .to_string(),
                    ));
                }
            }
        }

        let path = self.template_dir.join(filename);
        let bytes = tokio::fs::read(&path).await.map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                AppError::NotFound("Berkas templat tidak ditemukan di server.".to_string())
            } else {
                AppError::Internal(err.to_string())
            }
        })?;

        Ok((filename.to_string(), bytes))
    }
}

fn parse_allowed_template(filename: &str) -> Option<Option<String>> {
    if filename == "Form_Data_Keluarga_admin.xlsx" {
        return Some(None);
    }
    let rest = filename.strip_prefix("Form_Data_Keluarga_RW")?;
    let digits = rest.strip_suffix(".xlsx")?;
    if digits.len() != 2 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let num: u8 = digits.parse().ok()?;
    if (1..=12).contains(&num) {
        Some(Some(digits.to_string()))
    } else {
        None
    }
}
