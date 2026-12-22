//! MCP forge texts, role checks and the worker's task links.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::common::fixture::fixture;
use crate::common::http::{call_combined_as_worker, call_coord_tool, call_worker_tool};
use kas_app::{ForgeLinkRepo, ProjectScope, TaskService};
use kas_domain::{
    CiState, ForgeLink, ForgeLinkId, ForgeLinkKind, NewForgeLink, PrState, RoleName, TaskId,
    TaskSpec, TaskTitle,
};
use time::OffsetDateTime;

#[tokio::test]
async fn status_text_lists_pr_ci_blocked_reason_and_open_fix_tasks() {
    let fx = fixture("kas-mcp-forge-status").await;
    let task = seed_task(&fx, "Catalog search", Some(fx.worker_id)).await;
    let fix = seed_task(&fx, "Fix: money rounding", None).await;
    seed_link(
        &fx,
        task,
        pr_kind(),
        42,
        CiState::Success,
        Some("review required"),
    )
    .await;
    seed_link(
        &fx,
        fix,
        ForgeLinkKind::Thread {
            pr: 42,
            thread_id: "t1".into(),
        },
        42,
        CiState::None,
        None,
    )
    .await;
    let text = call_coord_tool(&fx, "get_forge_status", "{}").await;
    assert!(text.contains("PR #42"), "{text}");
    assert!(text.contains("open, CI passing"), "{text}");
    assert!(text.contains("blocked: review required"), "{text}");
    assert!(text.contains(&format!("open fix tasks: {fix}")), "{text}");
    assert!(text.starts_with("forge: not connected"), "{text}");
}

#[tokio::test]
async fn worker_task_text_includes_its_links() {
    let fx = fixture("kas-mcp-forge-task").await;
    let task = seed_task(&fx, "Cart page", Some(fx.worker_id)).await;
    seed_link(&fx, task, pr_kind(), 7, CiState::Pending, None).await;
    seed_link(&fx, task, ForgeLinkKind::Issue, 3, CiState::None, None).await;
    let text = call_worker_tool(&fx, "get_my_task", "{}").await;
    assert!(text.contains("links: PR #7"), "{text}");
    assert!(text.contains("CI running"), "{text}");
    assert!(text.contains("issue #3"), "{text}");
}

#[tokio::test]
async fn sync_needs_a_connection_and_workers_cannot_call_it() {
    let fx = fixture("kas-mcp-forge-sync").await;
    let refused = call_coord_tool(&fx, "sync_forge_now", "{}").await;
    assert!(refused.contains("not connected"), "{refused}");
    for tool in ["get_forge_status", "sync_forge_now"] {
        let reply = call_combined_as_worker(&fx, tool, "{}").await;
        assert!(
            reply.contains("coordinator toolset required"),
            "{tool}: {reply}"
        );
    }
}

fn pr_kind() -> ForgeLinkKind {
    ForgeLinkKind::PullRequest {
        branch: "kas/w/cart".into(),
        head_sha: "abc123".into(),
    }
}

async fn seed_task(
    fx: &crate::common::fixture::Fixture,
    title: &str,
    assignee: Option<kas_domain::AgentId>,
) -> TaskId {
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

async fn seed_link(
    fx: &crate::common::fixture::Fixture,
    task: TaskId,
    kind: ForgeLinkKind,
    number: u64,
    ci: CiState,
    blocked: Option<&str>,
) {
    let project = fx.app.projects().get(fx.project_id).await.expect("project");
    let link = ForgeLink::new(NewForgeLink {
        id: ForgeLinkId::from_uuid(fx.app.deps().ids.next_uuid()),
        project: fx.project_id,
        task,
        repo: project.repos()[0].id(),
        kind,
        number,
        url: format!("https://github.com/acme/app/pull/{number}"),
        state: PrState::Open,
        ci,
        blocked: blocked.map(str::to_owned),
        synced_at: OffsetDateTime::UNIX_EPOCH,
        cursor: None,
    })
    .expect("link");
    fx.forge_links.insert(&link).await.expect("insert");
}
