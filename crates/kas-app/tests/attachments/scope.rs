//! Foreign attachment ids look missing.

use super::{ready_files, store_shot};
use kas_app::ProjectScope;
use kas_domain::AttachmentId;
use uuid::Uuid;

#[path = "../support/same_missing.rs"]
mod same_missing;
use same_missing::{hide_pair, other_project};

#[tokio::test]
async fn get_and_image_content_hide_foreign_attachments_as_missing() {
    let (hx, _git, project, service) = ready_files().await;
    let own = store_shot(&service, project.id()).await;
    let (_other_git, other) = other_project(&hx.deps, "OtherAtt").await;
    let foreign = store_shot(&service, other.id()).await;
    let missing = AttachmentId::from_uuid(Uuid::from_u128(0x99));
    let scope = ProjectScope::Project(project.id());
    hide_pair(
        &service.get(scope, foreign.id()).await.unwrap_err(),
        &service.get(scope, missing).await.unwrap_err(),
        foreign.id(),
        missing,
    );
    hide_pair(
        &service
            .image_content(scope, foreign.id())
            .await
            .unwrap_err(),
        &service.image_content(scope, missing).await.unwrap_err(),
        foreign.id(),
        missing,
    );
    service
        .get(ProjectScope::Owner, own.id())
        .await
        .expect("own");
    service
        .get(ProjectScope::Owner, foreign.id())
        .await
        .expect("owner sees foreign");
}
