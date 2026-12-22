//! Composed daemon builds the plan service over SQLite.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::ProjectScope;
use kas_app::services::TaskService;
use kas_domain::{RoleName, TaskSpec, TaskTitle};

#[tokio::test]
async fn compose_builds_plan_service_and_context_pack() {
    let (composed, created, _dirs) = crate::common::compose_demo_project().await;
    composed
        .plan
        .overview(created.id(), None)
        .await
        .expect("plan overview");
    let task = TaskService::new(composed.deps.clone())
        .create(
            created.id(),
            TaskTitle::new("pack briefing").expect("title"),
            TaskSpec {
                description: "assemble a pack".into(),
                steps: Vec::new(),
                files: Vec::new(),
                acceptance: Vec::new(),
            },
            RoleName::new("core").expect("role"),
        )
        .await
        .expect("create task");
    let pack = composed
        .context
        .build(ProjectScope::Owner, task.id(), None)
        .await
        .expect("pack");
    assert_eq!(pack.task, task.id());
    drop(composed);
}
