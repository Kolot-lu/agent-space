//! Task seeding shared by the MCP forge and merge-queue tests.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::fixture::Fixture;
use kas_app::{ProjectScope, TaskService};
use kas_domain::{AgentId, RoleName, TaskId, TaskSpec, TaskTitle};

/// Creates a worker-role task, optionally assigned to `assignee`.
pub(crate) async fn seed_task(fx: &Fixture, title: &str, assignee: Option<AgentId>) -> TaskId {
    let tasks = TaskService::new(fx.app.deps().clone());
    let created = tasks
        .create(
            fx.project_id,
            TaskTitle::new(title).expect("title"),
            TaskSpec::default(),
            RoleName::new("worker").expect("role"),
        )
        .await
        .expect("create task");
    if let Some(agent) = assignee {
        tasks
            .assign(ProjectScope::Owner, created.id(), Some(agent))
            .await
            .expect("assign");
    }
    created.id()
}
