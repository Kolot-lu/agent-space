//! Composed daemon builds the plan service over SQLite.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::services::TaskService;
use kas_app::testing::monogram_new_project;
use kas_app::{ProjectScope, ProjectService};
use kas_daemon::compose;
use kas_domain::{RoleName, TaskSpec, TaskTitle};

#[tokio::test]
async fn compose_builds_plan_service_and_context_pack() {
    let data = tempfile::tempdir().expect("data dir");
    let composed = compose(crate::common::compose_options(&data, "token"))
        .await
        .expect("compose");
    let root = tempfile::tempdir().expect("project dir");
    let created = ProjectService::new(composed.deps.clone())
        .create(monogram_new_project("Demo", root.path().to_path_buf()))
        .await
        .expect("create project");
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
