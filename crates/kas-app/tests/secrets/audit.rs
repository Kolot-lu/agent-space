//! Audit listing rules of the secrets service.

use super::support::fixture;
use kas_app::{AppError, ProjectScope};

#[tokio::test]
async fn list_uses_needs_a_project_scope() {
    let fx = fixture().await;
    let err = fx
        .service
        .list_uses(ProjectScope::Owner, 10)
        .await
        .expect_err("owner");
    assert!(matches!(err, AppError::Validation(_)), "{err}");
}
