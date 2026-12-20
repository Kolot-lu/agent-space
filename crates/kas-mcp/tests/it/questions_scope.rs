//! Project scoping for coordinator question writes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::common::fixture::{create_other_project, fixture};
use super::common::http::{call_coord_tool, call_tool_as, call_worker_tool};
use super::common::questions::filed_id;
use kas_app::testing::sample_model;
use kas_domain::{AgentKind, AgentName, PermissionMode, RoleName};
use kas_mcp::{McpCaller, ToolsetKind};

const MISSING: &str = "00000000-0000-0000-0000-000000000099";

#[tokio::test]
async fn other_project_coordinator_cannot_answer_or_escalate() {
    let fx = fixture("kas-mcp-questions-scope").await;
    let filed = call_worker_tool(
        &fx,
        "ask_coordinator",
        r#"{"question":"Scope this question?"}"#,
    )
    .await;
    let id = filed_id(&filed);
    let (_git, other) = create_other_project(&fx).await;
    let coord = fx
        .agents
        .spawn(
            other.id(),
            AgentName::new("other-coord").expect("name"),
            RoleName::new("lead").expect("role"),
            AgentKind::Coordinator,
            sample_model(),
            PermissionMode::Manual,
        )
        .await
        .expect("other coordinator");
    fx.tokens
        .insert(
            "tok-other-coord",
            McpCaller {
                agent_id: coord.id(),
                project_id: other.id(),
                toolset: ToolsetKind::Coordinator,
            },
        )
        .expect("token");
    let missing = call_coord_tool(
        &fx,
        "answer_question",
        &format!(r#"{{"id":"{MISSING}","answer":"no"}}"#),
    )
    .await;
    let answer = call_tool_as(
        &fx,
        ToolsetKind::Coordinator,
        "tok-other-coord",
        "answer_question",
        &format!(r#"{{"id":"{id}","answer":"stolen"}}"#),
    )
    .await;
    let escalate = call_tool_as(
        &fx,
        ToolsetKind::Coordinator,
        "tok-other-coord",
        "escalate_question",
        &format!(r#"{{"id":"{id}"}}"#),
    )
    .await;
    assert!(missing.contains("not found"), "{missing}");
    assert!(answer.contains("not found"), "{answer}");
    assert!(escalate.contains("not found"), "{escalate}");
    assert!(!answer.contains("stolen"), "{answer}");
    assert!(!answer.contains("Scope this question?"), "{answer}");
    let listed = call_coord_tool(&fx, "list_questions", "{}").await;
    assert!(listed.contains(&id), "{listed}");
    assert!(listed.contains("open"), "{listed}");
}
