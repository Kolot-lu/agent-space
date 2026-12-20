//! MCP coordinator `get_overlaps` text.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::common::fixture::fixture;
use crate::common::http::call_coord_tool;
use kas_domain::{
    AgentKind, AgentName, PermissionMode, RoleName, TaskCommand, TaskSpec, TaskTitle,
};

#[tokio::test]
async fn get_overlaps_returns_one_line_per_pair() {
    let fx = fixture("kas-mcp-overlaps").await;
    let other = fx
        .agents
        .spawn(
            fx.project_id,
            AgentName::new("other").unwrap(),
            RoleName::new("core").unwrap(),
            AgentKind::Worker,
            kas_app::testing::sample_model(),
            PermissionMode::Manual,
        )
        .await
        .unwrap();
    start_task(&fx, "Alpha", fx.worker_id).await;
    start_task(&fx, "Beta", other.id()).await;
    let text = call_coord_tool(&fx, "get_overlaps", "{}").await;
    assert!(
        text.contains("Alpha / Beta: shared.rs") || text.contains("Beta / Alpha: shared.rs"),
        "{text}"
    );
}

async fn start_task(fx: &crate::common::fixture::Fixture, title: &str, agent: kas_domain::AgentId) {
    let spec = TaskSpec {
        files: vec![String::from("shared.rs")],
        ..TaskSpec::default()
    };
    let created = fx
        .app
        .tasks()
        .create(
            fx.project_id,
            TaskTitle::new(title).unwrap(),
            spec,
            RoleName::new("core").unwrap(),
        )
        .await
        .unwrap();
    fx.app
        .tasks()
        .assign(kas_app::ProjectScope::Owner, created.id(), Some(agent))
        .await
        .unwrap();
    fx.app
        .tasks()
        .apply(
            kas_app::ProjectScope::Owner,
            created.id(),
            TaskCommand::Start,
        )
        .await
        .unwrap();
}
