use crate::config::AppConfig;
use crate::service::auth_service::AuthService;
use crate::service::export_service::ExportService;
use crate::service::family_service::FamilyService;
use crate::service::health_service::HealthService;
use crate::service::report_service::ReportService;
use crate::service::template_service::TemplateService;

#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub health_service: HealthService,
    pub auth_service: AuthService,
    pub family_service: FamilyService,
    pub template_service: TemplateService,
    pub report_service: ReportService,
    pub export_service: ExportService,
}
