//! MCP remember, review and checkpoint tools hide foreign ids.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::common::fixture::{create_other_project, fixture};
use super::common::hide::{MISSING, hide};
use kas_domain::{MemoryKind, NewRecord, Sender, TaskSpec, TaskTitle};

#[tokio::test]
async fn remember_hides_foreign_task_and_record_links() {
    let fx = fixture("kas-mcp-scope-remember").await;
    let (_git, other) = create_other_project(&fx).await;
    let foreign_task = away_task(&fx, other.id()).await;
    hide_remember_link(&fx, "task", "task", &foreign_task.id().to_string()).await;
    let foreign = fx
        .app
        .memory()
        .remember(
            other.id(),
            Sender::User,
            NewRecord {
                kind: MemoryKind::Fact,
                title: "Away".into(),
                body: "other".into(),
                tags: Vec::new(),
                links: Vec::new(),
            },
        )
        .await
        .expect("record");
    hide_remember_link(&fx, "record", "record", &foreign.id().to_string()).await;
}

async fn hide_remember_link(
    fx: &super::common::fixture::Fixture,
    kind: &str,
    field: &str,
    foreign_id: &str,
) {
    hide(
        fx,
        "remember",
        &format!(
            r#"{{"kind":"fact","title":"Link","body":"x","links":[{{"type":"{kind}","{field}":"{foreign_id}"}}]}}"#
        ),
        &format!(
            r#"{{"kind":"fact","title":"Link","body":"x","links":[{{"type":"{kind}","{field}":"{MISSING}"}}]}}"#
        ),
        foreign_id,
    )
    .await;
}

#[tokio::test]
async fn review_and_checkpoints_hide_foreign_task() {
    let fx = fixture("kas-mcp-scope-review").await;
    let (_git, other) = create_other_project(&fx).await;
    let foreign = away_task(&fx, other.id()).await;
    let id = foreign.id().to_string();
    hide(
        &fx,
        "get_task_review",
        &format!(r#"{{"task":"{id}"}}"#),
        &format!(r#"{{"task":"{MISSING}"}}"#),
        &id,
    )
    .await;
    for tool in [
        "list_checkpoints",
        "create_checkpoint",
        "get_checkpoint_diff",
        "rollback_task",
    ] {
        let args = match tool {
            "create_checkpoint" => format!(r#"{{"task":"{id}","label":"x"}}"#),
            "get_checkpoint_diff" | "rollback_task" => {
                format!(r#"{{"task":"{id}","number":1}}"#)
            }
            _ => format!(r#"{{"task":"{id}"}}"#),
        };
        let missing_args = args.replace(&id, MISSING);
        hide(&fx, tool, &args, &missing_args, &id).await;
    }
    let stored = fx
        .app
        .deps()
        .tasks
        .get(foreign.id())
        .await
        .expect("get")
        .expect("row");
    assert_eq!(stored.assignee(), None);
}

async fn away_task(
    fx: &super::common::fixture::Fixture,
    project: kas_domain::ProjectId,
) -> kas_domain::Task {
    fx.app
        .tasks()
        .create(
            project,
            TaskTitle::new("AwayTask").unwrap(),
            TaskSpec::default(),
            kas_domain::RoleName::new("core").unwrap(),
        )
        .await
        .expect("task")
}
