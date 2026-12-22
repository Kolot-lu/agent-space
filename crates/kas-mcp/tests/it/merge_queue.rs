//! MCP merge-queue texts and role checks.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::common::fixture::fixture;
use crate::common::http::{call_combined_as_worker, call_coord_tool, call_worker_tool};
use kas_app::{MergeQueueRepo, ProjectScope, TaskService};
use kas_domain::{
    MergeEntry, MergeEntryId, MergeFailure, MergeStep, NewMergeEntry, RoleName, TaskSpec, TaskTitle,
};
use time::OffsetDateTime;

#[tokio::test]
async fn get_merge_queue_texts_and_worker_scope() {
    let fx = fixture("kas-mcp-merge-queue").await;
    let own = seed_task(&fx, "Own", Some(fx.worker_id)).await;
    let other = seed_task(&fx, "Other", None).await;
    seed_entry(&fx, own, MergeStep::Queued, 1).await;
    seed_entry(&fx, other, MergeStep::Queued, 2).await;
    let coord = call_coord_tool(&fx, "get_merge_queue", "{}").await;
    assert!(coord.contains("queued #"), "{coord}");
    let worker = call_worker_tool(&fx, "get_merge_queue", "{}").await;
    assert!(worker.contains("queued #"), "{worker}");
    assert_eq!(worker.lines().count(), 1, "{worker}");
}

#[tokio::test]
async fn coordinator_cancel_retry_and_set_checks() {
    let fx = fixture("kas-mcp-merge-queue-ops").await;
    let task = seed_task(&fx, "Ops", Some(fx.worker_id)).await;
    let queued = seed_entry(&fx, task, MergeStep::Queued, 1).await;
    let cancelled = call_coord_tool(
        &fx,
        "cancel_merge",
        &format!(r#"{{"task":"{}"}}"#, queued.task()),
    )
    .await;
    assert!(cancelled.contains("cancelled"), "{cancelled}");

    let blocked = seed_entry(
        &fx,
        task,
        MergeStep::Blocked {
            reason: MergeFailure::TargetMoving,
        },
        3,
    )
    .await;
    let retried = call_coord_tool(
        &fx,
        "retry_merge",
        &format!(r#"{{"entry":"{}"}}"#, blocked.id()),
    )
    .await;
    assert!(retried.contains("retried"), "{retried}");

    let project = fx.app.projects().get(fx.project_id).await.expect("project");
    let repo = project.repos()[0].id();
    let set = call_coord_tool(
        &fx,
        "set_merge_checks",
        &format!(r#"{{"repo":"{repo}","checks":[{{"name":"fmt","argv":["true"]}}]}}"#),
    )
    .await;
    assert!(set.contains("merge check"), "{set}");
}

#[tokio::test]
async fn worker_cannot_cancel_retry_or_set() {
    let fx = fixture("kas-mcp-merge-queue-role").await;
    let task = seed_task(&fx, "Role", Some(fx.worker_id)).await;
    let entry = seed_entry(&fx, task, MergeStep::Queued, 1).await;
    for (tool, args) in [
        ("cancel_merge", format!(r#"{{"task":"{}"}}"#, entry.task())),
        ("retry_merge", format!(r#"{{"entry":"{}"}}"#, entry.id())),
        (
            "set_merge_checks",
            r#"{"repo":"00000000-0000-0000-0000-000000000001","checks":[]}"#.into(),
        ),
    ] {
        let text = call_combined_as_worker(&fx, tool, &args).await;
        assert!(
            text.contains("coordinator toolset required") || text.contains("error"),
            "{tool}: {text}"
        );
    }
}

async fn seed_task(
    fx: &crate::common::fixture::Fixture,
    title: &str,
    assignee: Option<kas_domain::AgentId>,
) -> kas_domain::TaskId {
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

async fn seed_entry(
    fx: &crate::common::fixture::Fixture,
    task: kas_domain::TaskId,
    step: MergeStep,
    _n: u128,
) -> MergeEntry {
    let project = fx.app.projects().get(fx.project_id).await.expect("project");
    let repo = &project.repos()[0];
    let mut entry = MergeEntry::new(NewMergeEntry {
        id: MergeEntryId::from_uuid(fx.app.deps().ids.next_uuid()),
        project: fx.project_id,
        task,
        repo: repo.id(),
        repo_name: repo.name().to_string(),
        branch: format!("kas/{task}"),
        target: repo.default_branch().to_string(),
        now: OffsetDateTime::UNIX_EPOCH,
    })
    .expect("entry");
    if let MergeStep::Blocked { .. } = step {
        entry
            .advance_to(MergeStep::Updating, OffsetDateTime::UNIX_EPOCH)
            .expect("to updating");
        entry
            .advance_to(step, OffsetDateTime::UNIX_EPOCH)
            .expect("to blocked");
    }
    fx.merge_entries.insert(&entry).await.expect("seed");
    entry
}
