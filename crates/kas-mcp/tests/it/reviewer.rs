//! MCP `submit_review` and `get_review`.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use super::common::fixture::fixture;
use super::common::http::{call_coord_tool, call_tool_as, call_worker_tool};
use kas_app::testing::{assign_and_start, create_titled_task};
use kas_domain::{AgentKind, ReviewerPolicy};
use kas_mcp::{McpCaller, ToolsetKind};

async fn enable_and_complete(fx: &super::common::fixture::Fixture) -> kas_domain::TaskId {
    fx.app
        .reviewer()
        .expect("reviewer")
        .set_policy(fx.project_id, ReviewerPolicy::new(true, None))
        .await
        .expect("enable");
    let created = create_titled_task(fx.app.tasks(), fx.project_id, "mcp review").await;
    assign_and_start(fx.app.tasks(), created, fx.worker_id).await;
    let text = call_worker_tool(fx, "complete_task", r#"{"summary":"done"}"#).await;
    assert!(text.contains("completed"), "{text}");
    let task = fx
        .app
        .tasks()
        .list(fx.project_id)
        .await
        .expect("tasks")
        .into_iter()
        .find(|task| task.title().as_str() == "mcp review")
        .expect("task");
    task.id()
}

async fn reviewer_token(fx: &super::common::fixture::Fixture) -> String {
    let agents = fx.agents.list(fx.project_id).await.expect("agents");
    let reviewer = agents
        .iter()
        .find(|agent| agent.role().as_str() == "reviewer" && agent.kind() == AgentKind::Worker)
        .expect("reviewer agent");
    fx.tokens
        .insert(
            "tok-reviewer",
            McpCaller {
                agent_id: reviewer.id(),
                project_id: fx.project_id,
                toolset: ToolsetKind::Worker,
            },
        )
        .expect("token");
    "tok-reviewer".into()
}

#[tokio::test]
async fn submit_review_happy_path_and_get_review_text() {
    let fx = fixture("kas-mcp-reviewer-happy").await;
    let task = enable_and_complete(&fx).await;
    let token = reviewer_token(&fx).await;
    let submitted = call_tool_as(
        &fx,
        ToolsetKind::Worker,
        &token,
        "submit_review",
        r#"{"verdict":"approve","summary":"ok","findings":[{"severity":"nit","text":"name it"}]}"#,
    )
    .await;
    assert!(submitted.contains("submitted"), "{submitted}");
    let text = call_coord_tool(&fx, "get_review", &format!(r#"{{"task":"{task}"}}"#)).await;
    assert!(text.contains("state: done"), "{text}");
    assert!(text.contains("verdict: approve"), "{text}");
    assert!(text.contains("name it"), "{text}");
}

#[tokio::test]
async fn submit_review_from_the_wrong_agent_is_refused() {
    let fx = fixture("kas-mcp-reviewer-wrong").await;
    let _ = enable_and_complete(&fx).await;
    let text = call_worker_tool(
        &fx,
        "submit_review",
        r#"{"verdict":"approve","summary":"nope","findings":[]}"#,
    )
    .await;
    assert!(
        text.to_ascii_lowercase().contains("running reviewer")
            || text.to_ascii_lowercase().contains("only accepted"),
        "{text}"
    );
}
