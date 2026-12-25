//! MCP rule tools on fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::memory_support::task_id_from;
use crate::common::fixture::fixture;
use crate::common::http::{call_coord_tool, call_worker_tool, post_json, router_for};
use kas_app::ProjectScope;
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
        .assign(
            ProjectScope::Owner,
            id.parse().expect("task id"),
            Some(fx.worker_id),
        )
        .await
        .expect("assign");
    let listed = call_worker_tool(&fx, "get_rules", "{}").await;
    assert!(listed.contains("Project wide"), "{listed}");
    assert!(!listed.contains("Ui only"), "{listed}");
}

#[tokio::test]
async fn propose_rule_answer_shows_a_duplicate_line() {
    let fx = fixture("kas-mcp-rules-dup").await;
    fx.app
        .rules()
        .expect("rules")
        .add_by_user(
            fx.project_id,
            kas_app::RuleInput {
                title: "Always run clippy before commit".into(),
                body: "Always run clippy before commit".into(),
                scope: RuleScope::Project,
                tags: Vec::new(),
                reason: None,
            },
        )
        .await
        .expect("active");
    let answer = call_worker_tool(
        &fx,
        "propose_rule",
        r#"{"text":"Always run clippy before a commit."}"#,
    )
    .await;
    assert!(answer.contains("waits for the user"), "{answer}");
    assert!(
        answer.contains("possible duplicate of \"Always run clippy before commit\""),
        "{answer}"
    );
}

#[tokio::test]
async fn worker_cannot_list_stale_rules() {
    assert_worker_tool_refused("kas-mcp-rules-stale", "list_stale_rules", "{}").await;
}

#[tokio::test]
async fn worker_cannot_retire_a_rule() {
    assert_worker_tool_refused(
        "kas-mcp-rules-retire",
        "retire_rule",
        r#"{"id":"00000000-0000-0000-0000-000000000001"}"#,
    )
    .await;
}

async fn assert_worker_tool_refused(leaf: &str, name: &str, arguments: &str) {
    let fx = fixture(leaf).await;
    let router = router_for(&fx, ToolsetKind::Worker);
    let body = format!(
        r#"{{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{{"name":"{name}","arguments":{arguments}}}}}"#
    );
    let (_status, value) = post_json(router, Some("tok-worker"), &body).await;
    let text = value.to_string().to_lowercase();
    assert!(
        text.contains("error") || text.contains("unknown") || text.contains("not found"),
        "{value}"
    );
}

#[tokio::test]
async fn coordinator_reviews_proposals_with_reasons_in_the_feed() {
    let fx = fixture("kas-mcp-rules-review").await;
    for text in ["Keep handlers thin always.", "Use tabs in every file."] {
        call_worker_tool(&fx, "propose_rule", &format!(r#"{{"text":"{text}"}}"#)).await;
    }
    let listed = call_coord_tool(&fx, "list_rule_proposals", "{}").await;
    let id_of = |needle: &str| {
        listed
            .lines()
            .find(|line| line.contains(needle))
            .and_then(|line| line.split_whitespace().next())
            .expect("id")
            .to_owned()
    };
    let keep = id_of("Keep handlers thin");
    let drop = id_of("Use tabs");
    let foreign = "00000000-0000-4000-8000-000000000099";
    let answer = call_coord_tool(
        &fx,
        "review_rule_proposals",
        &format!(
            r#"{{"decisions":[{{"rule_id":"{keep}","decision":"approve"}},{{"rule_id":"{drop}","decision":"reject","reason":"contradicts rustfmt"}},{{"rule_id":"{foreign}","decision":"approve"}}]}}"#
        ),
    )
    .await;
    assert!(
        answer.starts_with("approved 1, rejected 1, failed 1; batch "),
        "{answer}"
    );
    assert!(
        answer.contains(&format!("{foreign} not approved")),
        "{answer}"
    );
    let feed = fx
        .app
        .reports()
        .expect("reports")
        .list_feed(fx.project_id, None, 10)
        .await
        .expect("feed");
    assert!(
        feed.iter().any(|entry| entry.text()
            == "Coordinator approved 1 and rejected 1 rule proposals: contradicts rustfmt"),
        "{feed:?}"
    );
    let left = call_coord_tool(&fx, "list_rule_proposals", "{}").await;
    assert!(!left.contains("Keep handlers thin"), "{left}");
    assert!(!left.contains("Use tabs"), "{left}");
}

#[tokio::test]
async fn review_rejects_a_bad_decision_word_before_changing_anything() {
    let fx = fixture("kas-mcp-rules-review-bad").await;
    call_worker_tool(
        &fx,
        "propose_rule",
        r#"{"text":"Keep handlers thin always."}"#,
    )
    .await;
    let listed = call_coord_tool(&fx, "list_rule_proposals", "{}").await;
    let id = listed
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().next())
        .expect("id");
    let answer = call_coord_tool(
        &fx,
        "review_rule_proposals",
        &format!(r#"{{"decisions":[{{"rule_id":"{id}","decision":"maybe"}}]}}"#),
    )
    .await;
    assert!(answer.contains("approve or reject"), "{answer}");
    let still = call_coord_tool(&fx, "list_rule_proposals", "{}").await;
    assert!(still.contains("Keep handlers thin"), "{still}");
}

#[tokio::test]
async fn worker_cannot_review_rule_proposals() {
    assert_worker_tool_refused(
        "kas-mcp-rules-review-worker",
        "review_rule_proposals",
        r#"{"decisions":[]}"#,
    )
    .await;
}

async fn import_many(fx: &crate::common::fixture::Fixture, count: usize) {
    let rules = fx.app.rules().expect("rules");
    for index in 0..count {
        let title = format!("Imported rule number {index} about code style");
        let mut input = kas_app::RuleInput {
            title: title.clone(),
            body: title,
            scope: RuleScope::Project,
            tags: vec!["style".into()],
            reason: None,
        };
        if index % 2 == 0 {
            input.scope = RuleScope::Role(RoleName::new("core").expect("role"));
        }
        rules
            .propose(
                fx.project_id,
                kas_domain::Sender::System,
                kas_domain::RuleSource::Import,
                input,
            )
            .await
            .expect("import");
    }
}

#[tokio::test]
async fn many_proposals_list_as_a_small_summary() {
    let fx = fixture("kas-mcp-rules-summary").await;
    import_many(&fx, 150).await;
    let summary = call_coord_tool(&fx, "list_rule_proposals", "{}").await;
    assert!(summary.starts_with("150 proposals"), "{summary}");
    assert!(summary.contains("by source: import 150"), "{summary}");
    assert!(summary.contains("by tag: style 150"), "{summary}");
    assert!(summary.lines().count() <= 14, "{summary}");
    assert!(summary.len() < 1500, "{} bytes\n{summary}", summary.len());
    let page = call_coord_tool(&fx, "list_rule_proposals", r#"{"full":true,"limit":10}"#).await;
    assert_eq!(page.lines().count(), 11, "{page}");
    assert!(page.contains("offset=10 for more"), "{page}");
    let filtered = call_coord_tool(
        &fx,
        "list_rule_proposals",
        r#"{"full":true,"source":"imported","scope":"project","limit":3}"#,
    )
    .await;
    assert!(filtered.contains("of 75; offset=3"), "{filtered}");
}

#[tokio::test]
async fn selector_rejects_all_imported_except_listed_ids_with_one_feed_line() {
    let fx = fixture("kas-mcp-rules-selector").await;
    import_many(&fx, 30).await;
    let listed = call_coord_tool(&fx, "list_rule_proposals", r#"{"full":true,"limit":2}"#).await;
    let keep = listed
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().next())
        .expect("id");
    let answer = call_coord_tool(
        &fx,
        "review_rule_proposals",
        &format!(
            r#"{{"selectors":[{{"select":{{"source":"imported"}},"decision":"reject","reason":"noise"}}],"decisions":[{{"rule_id":"{keep}","decision":"approve","reason":"needed"}}]}}"#
        ),
    )
    .await;
    assert!(
        answer.starts_with("approved 1, rejected 29, failed 0; batch "),
        "{answer}"
    );
    let feed = fx
        .app
        .reports()
        .expect("reports")
        .list_feed(fx.project_id, None, 50)
        .await
        .expect("feed");
    let lines: Vec<_> = feed
        .iter()
        .filter(|entry| entry.text().starts_with("Coordinator "))
        .collect();
    assert_eq!(lines.len(), 1, "{feed:?}");
    assert_eq!(
        lines[0].text(),
        "Coordinator approved 1 and rejected 29 rule proposals"
    );
    let left = call_coord_tool(&fx, "list_rule_proposals", "{}").await;
    assert_eq!(left, "(no proposals)");
}

#[tokio::test]
async fn selector_without_a_filter_is_refused() {
    let fx = fixture("kas-mcp-rules-selector-empty").await;
    import_many(&fx, 2).await;
    let answer = call_coord_tool(
        &fx,
        "review_rule_proposals",
        r#"{"selectors":[{"select":{},"decision":"reject"}]}"#,
    )
    .await;
    assert!(answer.contains("selector needs"), "{answer}");
}
