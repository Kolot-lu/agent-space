//! Foreign task ids look missing on checkpoint methods.

use super::*;
use kas_app::ProjectScope;

#[path = "../support/same_missing.rs"]
mod same_missing;
use same_missing::{hide_pair, other_project};

#[tokio::test]
async fn checkpoint_methods_hide_foreign_tasks_as_missing() {
    let fx = fixture().await;
    let (_git, other) = other_project(&fx.deps, "OtherCp").await;
    let foreign = kas_app::testing::create_titled_task(&fx.tasks, other.id(), "Away")
        .await
        .id();
    let missing = kas_domain::TaskId::from_uuid(Uuid::from_u128(0x99));
    let scope = ProjectScope::Project(fx.project);
    hide_pair(
        &fx.checkpoints.list(scope, foreign).await.unwrap_err(),
        &fx.checkpoints.list(scope, missing).await.unwrap_err(),
        foreign,
        missing,
    );
    hide_pair(
        &fx.checkpoints
            .create(scope, foreign, "x".into())
            .await
            .unwrap_err(),
        &fx.checkpoints
            .create(scope, missing, "x".into())
            .await
            .unwrap_err(),
        foreign,
        missing,
    );
    hide_pair(
        &fx.checkpoints.diff(scope, foreign, 1).await.unwrap_err(),
        &fx.checkpoints.diff(scope, missing, 1).await.unwrap_err(),
        foreign,
        missing,
    );
    hide_pair(
        &fx.checkpoints
            .rollback(scope, foreign, 1)
            .await
            .unwrap_err(),
        &fx.checkpoints
            .rollback(scope, missing, 1)
            .await
            .unwrap_err(),
        foreign,
        missing,
    );
    let stored = fx.deps.tasks.get(foreign).await.unwrap().expect("row");
    assert!(matches!(*stored.status(), TaskStatus::Todo));
}
