//! Foreign task ids look missing on review methods.

use super::*;
use kas_app::ProjectScope;

#[path = "../support/same_missing.rs"]
mod same_missing;
use same_missing::hide_pair;

async fn foreign_task(fx: &Fixture) -> TaskId {
    let other = ProjectId::from_uuid(Uuid::from_u128(11));
    let mut project = Project::new(
        other,
        ProjectName::new("ReviewAway").expect("name"),
        OffsetDateTime::UNIX_EPOCH,
    );
    let root = std::env::temp_dir().join("kas-review-away");
    let _ = std::fs::create_dir_all(&root);
    project
        .set_root(std::fs::canonicalize(&root).unwrap_or(root))
        .expect("root");
    fx.deps.projects.save(&project).await.expect("save");
    kas_app::testing::create_titled_task(&fx.tasks, other, "Away")
        .await
        .id()
}

#[tokio::test]
async fn review_methods_hide_foreign_tasks_as_missing() {
    let fx = fixture().await;
    let foreign = foreign_task(&fx).await;
    let missing = TaskId::from_uuid(Uuid::from_u128(0x99));
    let scope = ProjectScope::Project(fx.project);
    hide_review(&fx, scope, foreign, missing, "get").await;
    hide_review(&fx, scope, foreign, missing, "approve").await;
    hide_review(&fx, scope, foreign, missing, "send_back").await;
    let stored = fx.deps.tasks.get(foreign).await.unwrap().unwrap();
    assert!(matches!(stored.status(), TaskStatus::Todo));
}

async fn hide_review(
    fx: &Fixture,
    scope: ProjectScope,
    foreign: TaskId,
    missing: TaskId,
    op: &str,
) {
    let (err_f, err_m) = match op {
        "get" => (
            fx.review.get(scope, foreign).await.unwrap_err(),
            fx.review.get(scope, missing).await.unwrap_err(),
        ),
        "approve" => (
            fx.review.approve(scope, foreign).await.unwrap_err(),
            fx.review.approve(scope, missing).await.unwrap_err(),
        ),
        _ => (
            fx.review
                .send_back(scope, foreign, "back".into())
                .await
                .unwrap_err(),
            fx.review
                .send_back(scope, missing, "back".into())
                .await
                .unwrap_err(),
        ),
    };
    hide_pair(&err_f, &err_m, foreign, missing);
}
