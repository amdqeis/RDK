use crate::repository::health_repo::HealthRepo;

#[derive(Clone)]
pub struct HealthService {
    repo: HealthRepo,
}

impl HealthService {
    pub fn new(repo: HealthRepo) -> Self {
        Self { repo }
    }

    pub async fn check(&self) -> (bool, bool) {
        self.repo.check().await
    }
}
