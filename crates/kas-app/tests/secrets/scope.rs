//! Foreign secret ids look missing.

use super::support::{fixture, new_secret, secret_value};
use kas_app::ProjectScope;
use kas_domain::{SecretId, SecretScope};
use uuid::Uuid;

#[path = "../support/same_missing.rs"]
mod same_missing;
use same_missing::{hide_pair, other_project};

#[tokio::test]
async fn update_and_delete_hide_foreign_secrets_as_missing() {
    let fx = fixture().await;
    let (_git, other) = other_project(&fx.deps, "OtherSecrets").await;
    let foreign = fx
        .service
        .create(
            other.id(),
            new_secret(SecretScope::Project, "default", "FOREIGN"),
            secret_value("fake-foreign"),
        )
        .await
        .expect("foreign");
    let missing = SecretId::from_uuid(Uuid::from_u128(0x99));
    let scope = ProjectScope::Project(fx.project);
    hide_pair(
        &fx.service
            .update(scope, foreign.id(), Some("x".into()), None)
            .await
            .unwrap_err(),
        &fx.service
            .update(scope, missing, Some("x".into()), None)
            .await
            .unwrap_err(),
        foreign.id(),
        missing,
    );
    hide_pair(
        &fx.service.delete(scope, foreign.id()).await.unwrap_err(),
        &fx.service.delete(scope, missing).await.unwrap_err(),
        foreign.id(),
        missing,
    );
    let kept = fx.service.list(other.id(), None, None).await.expect("list");
    assert_eq!(kept.len(), 1);
}
