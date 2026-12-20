//! Context pack enqueues missing summaries and still builds.

use super::support::fixture;
use kas_app::ProjectScope;
use kas_app::services::{ContextService, TaskService};
use kas_domain::{RoleName, TaskSpec, TaskTitle};

#[tokio::test]
async fn missing_summary_is_enqueued_and_the_pack_still_builds() {
    let fx = fixture().await;
    let memory = std::sync::Arc::clone(&fx.service);
    let context = ContextService::new(fx.deps.clone(), std::sync::Arc::clone(&memory));
    let tasks = TaskService::new(fx.deps.clone());
    let task = tasks
        .create(
            fx.project,
            TaskTitle::new("pack briefing").expect("title"),
            TaskSpec {
                description: "assemble a pack".into(),
                steps: vec!["read the card".into()],
                files: vec!["src/lib.rs".into()],
                acceptance: vec!["budget holds".into()],
            },
            RoleName::new("core").expect("role"),
        )
        .await
        .expect("task");
    let pack = context
        .build(ProjectScope::Owner, task.id(), None)
        .await
        .expect("pack");
    assert_ne!(pack.render(), "");
    let pending = memory.pending_summaries();
    assert!(
        pending
            .iter()
            .any(|(_, path)| path.is_empty() || path == "src"),
        "{pending:?}"
    );
}
