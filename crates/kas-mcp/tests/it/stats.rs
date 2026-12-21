//! Coordinator `get_model_stats` text, with and without hints.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::common::fixture::{fixture, settings_model};
use super::common::http::call_coord_tool;
use kas_app::{ProjectScope, TaskService};
use kas_domain::{ProviderId, RoleName, TaskCommand, TokenUsage, UsageEntry};

#[tokio::test]
async fn get_model_stats_without_hints_lists_rows() {
    let fx = fixture("kas-mcp-stats-wt").await;
    finish_one(&fx, "claude", "opus", 40).await;
    let text = call_coord_tool(&fx, "get_model_stats", "{}").await;
    assert!(text.contains("opus"), "{text}");
    assert!(text.contains("core"), "{text}");
    assert!(!text.contains("fewer tokens"), "{text}");
    assert!(!text.to_ascii_lowercase().contains("cost"), "{text}");
    assert!(!text.contains('$'), "{text}");
}

#[tokio::test]
async fn get_model_stats_with_hints_suggests_cheaper_model() {
    let fx = fixture("kas-mcp-stats-hints-wt").await;
    fx.settings
        .set_role_override(
            fx.project_id,
            RoleName::new("core").expect("role"),
            Some(settings_model("claude", "opus")),
        )
        .await
        .expect("role model");
    for _ in 0..5 {
        finish_one(&fx, "claude", "opus", 100).await;
    }
    for _ in 0..5 {
        finish_one(&fx, "claude", "sonnet", 50).await;
    }
    let text = call_coord_tool(&fx, "get_model_stats", r#"{"window":"all"}"#).await;
    assert!(text.contains("for core:"), "{text}");
    assert!(text.contains("sonnet"), "{text}");
    assert!(text.contains("fewer tokens per task"), "{text}");
    assert!(!text.contains('$'), "{text}");
}

async fn finish_one(
    fx: &super::common::fixture::Fixture,
    provider: &str,
    model: &str,
    tokens: u64,
) {
    let tasks = TaskService::new(fx.app.deps().clone());
    let title = format!(
        "{provider}-{model}-{tokens}-{}",
        fx.app.deps().ids.next_uuid()
    );
    let task = tasks
        .create(
            fx.project_id,
            kas_domain::TaskTitle::new(&title).expect("title"),
            kas_domain::TaskSpec::default(),
            RoleName::new("core").expect("role"),
        )
        .await
        .expect("task");
    tasks
        .assign(ProjectScope::Owner, task.id(), Some(fx.worker_id))
        .await
        .expect("assign");
    tasks
        .apply(ProjectScope::Owner, task.id(), TaskCommand::Start)
        .await
        .expect("start");
    tasks
        .apply(ProjectScope::Owner, task.id(), TaskCommand::SubmitForReview)
        .await
        .expect("review");
    let done = tasks
        .apply(ProjectScope::Owner, task.id(), TaskCommand::Approve)
        .await
        .expect("done");
    fx.usage_repo
        .append(&UsageEntry::new(
            fx.app.deps().clock.now(),
            fx.project_id,
            fx.worker_id,
            Some(done.id()),
            RoleName::new("core").expect("role"),
            (
                ProviderId::new(provider).expect("provider"),
                model.to_owned(),
            ),
            TokenUsage {
                input: tokens,
                output: 0,
                cache_read: 0,
                cache_write: 0,
            },
        ))
        .await
        .expect("ledger");
}
