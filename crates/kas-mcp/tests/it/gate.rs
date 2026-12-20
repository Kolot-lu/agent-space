//! Worker `complete_task` returns completion-gate lines and leaves the task in progress.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::common::fixture::fixture;
use super::common::http::{call_coord_tool, call_worker_tool};
use kas_app::RuleInput;
use kas_domain::{CheckKind, RuleCheck, RuleScope, TaskCommand, TaskId, TaskStatus};
use std::str::FromStr;

#[tokio::test]
async fn complete_task_returns_gate_lines_and_stays_in_progress() {
    let fx = fixture("kas-mcp-gate-wt").await;
    let rules = fx.app.rules().expect("rules");
    let view = rules
        .add_by_user(
            fx.project_id,
            RuleInput {
                title: "Tests must pass".into(),
                body: "Tests must pass".into(),
                scope: RuleScope::Project,
                tags: Vec::new(),
                reason: None,
            },
        )
        .await
        .expect("rule");
    rules
        .set_checks(
            fx.project_id,
            view.record.id(),
            vec![RuleCheck {
                kind: CheckKind::Daemon,
                reference: "tests_pass".into(),
            }],
        )
        .await
        .expect("checks");
    let created = call_coord_tool(
        &fx,
        "create_task",
        r#"{"title":"Ship gated","role":"core"}"#,
    )
    .await;
    let id = created
        .split("id=")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .expect("id");
    let assigned = call_coord_tool(
        &fx,
        "assign_task",
        &format!(r#"{{"task":"{id}","agent":"{}"}}"#, fx.worker_id),
    )
    .await;
    assert!(assigned.contains("assigned"), "{assigned}");
    let task_id = TaskId::from_str(id).expect("task id");
    fx.app
        .tasks()
        .apply(kas_app::ProjectScope::Owner, task_id, TaskCommand::Start)
        .await
        .expect("start");
    let err = call_worker_tool(&fx, "complete_task", r#"{"summary":"done"}"#).await;
    assert!(
        err.contains(
            "rule \"Tests must pass\" (tests_pass): no test run through run_command since the task started"
        ),
        "{err}"
    );
    let saved = fx
        .app
        .tasks()
        .get(kas_app::ProjectScope::Owner, task_id)
        .await
        .expect("task");
    assert_eq!(saved.status(), &TaskStatus::InProgress);
    assert_eq!(saved.summary(), None);
}
