//! MCP rule tools on fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::memory_support::task_id_from;
use crate::common::fixture::fixture;
use crate::common::http::{call_coord_tool, call_worker_tool, post_json, router_for};
use kas_domain::{RoleName, RuleScope};
use kas_mcp::ToolsetKind;

#[tokio::test]
async fn worker_proposes_until_the_cap_and_coordinator_lists_and_retires() {
    let fx = fixture("kas-mcp-rules-propose").await;
    for index in 0..5 {
        let text = format!("Keep proposal {index} short.");
        let answer = call_worker_tool(
            &fx,
            "propose_rule",
            &format!(r#"{{"text":"{text}","reason":"habit"}}"#),
        )
        .await;
        assert!(answer.contains("waits for the user"), "{answer}");
    }
    let refused = call_worker_tool(
        &fx,
        "propose_rule",
        r#"{"text":"Sixth proposal waits too."}"#,
    )
    .await;
    assert!(
        refused.contains("error:") && refused.contains("5 open"),
        "{refused}"
    );
    let listed = call_coord_tool(&fx, "list_rule_proposals", "{}").await;
    assert!(listed.contains("Keep proposal 0"), "{listed}");
    assert!(listed.contains("reason=habit"), "{listed}");
    let id = listed
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().next())
        .expect("id");
    let retired = call_coord_tool(
        &fx,
        "retire_rule",
        &format!(r#"{{"id":"{id}","reason":"no"}}"#),
    )
    .await;
    assert_eq!(retired, id);
}

#[tokio::test]
async fn worker_get_rules_returns_only_matching_active_rules() {
    let fx = fixture("kas-mcp-rules-get").await;
    let rules = fx.app.rules().expect("rules");
    rules
        .add_by_user(
            fx.project_id,
            kas_app::RuleInput {
                title: "Project wide".into(),
                body: "Project wide".into(),
                scope: RuleScope::Project,
                tags: Vec::new(),
                reason: None,
            },
        )
        .await
        .expect("project");
    rules
        .add_by_user(
            fx.project_id,
            kas_app::RuleInput {
                title: "Ui only".into(),
                body: "Ui only".into(),
                scope: RuleScope::Role(RoleName::new("ui").expect("role")),
                tags: Vec::new(),
                reason: None,
            },
        )
        .await
        .expect("ui");
    let created =
        call_coord_tool(&fx, "create_task", r#"{"title":"core task","role":"core"}"#).await;
    let id = task_id_from(&created);
    fx.app
        .tasks()
        .assign(id.parse().expect("task id"), Some(fx.worker_id))
        .await
        .expect("assign");
    let listed = call_worker_tool(&fx, "get_rules", "{}").await;
    assert!(listed.contains("Project wide"), "{listed}");
    assert!(!listed.contains("Ui only"), "{listed}");
}

#[tokio::test]
async fn worker_cannot_retire_a_rule() {
    let fx = fixture("kas-mcp-rules-retire").await;
    let router = router_for(&fx, ToolsetKind::Worker);
    let body = r#"{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"retire_rule","arguments":{"id":"00000000-0000-0000-0000-000000000001"}}}"#;
    let (_status, value) = post_json(router, Some("tok-worker"), body).await;
    let text = value.to_string().to_lowercase();
    assert!(
        text.contains("error") || text.contains("unknown") || text.contains("not found"),
        "{value}"
    );
}
