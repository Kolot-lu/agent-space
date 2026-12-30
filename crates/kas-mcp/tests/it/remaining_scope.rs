//! Remaining MCP tools hide another project's ids as not found.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::common::commands::long_script;
use super::common::fixture::{create_other_project, fixture};
use super::common::hide::{MISSING, hide};
use super::common::http::{call_coord_tool, call_worker_tool};
use super::common::questions::filed_id;
use kas_app::{CommandLimits, ProjectScope, RunCommandRequest};
use kas_domain::{CommandClass, MemoryKind, NewRecord, Sender, WaitMode};

#[tokio::test]
async fn answer_question_hides_foreign_record() {
    let fx = fixture("kas-mcp-scope-answer-record").await;
    let filed = call_worker_tool(&fx, "ask_coordinator", r#"{"question":"Cite?"}"#).await;
    let id = filed_id(&filed);
    let (_git, other) = create_other_project(&fx).await;
    let foreign = remember_away(&fx, other.id(), MemoryKind::Fact, "CiteAway", "cite other").await;
    hide(
        &fx,
        "answer_question",
        &format!(
            r#"{{"id":"{id}","answer":"from record","record":"{}"}}"#,
            foreign.id()
        ),
        &format!(r#"{{"id":"{id}","answer":"from record","record":"{MISSING}"}}"#),
        &foreign.id().to_string(),
    )
    .await;
    let listed = call_coord_tool(&fx, "list_questions", "{}").await;
    assert!(listed.contains(&id), "{listed}");
    assert_eq!(
        fx.app
            .questions()
            .expect("questions")
            .get(ProjectScope::Owner, id.parse().expect("qid"))
            .await
            .expect("open")
            .status(),
        kas_domain::QuestionStatus::Open
    );
}

#[tokio::test]
async fn command_tools_hide_foreign_runs() {
    let fx = fixture("kas-mcp-scope-commands").await;
    let (_git, other) = create_other_project(&fx).await;
    fx.commands
        .set_limits(CommandLimits {
            heavy_cap: 1,
            ..CommandLimits::default()
        })
        .await
        .expect("limits");
    fx.command_runner.push_script(long_script());
    fx.command_runner.push_script(long_script());
    let running = detached_run(&fx, other.id(), vec!["cargo".into(), "test".into()]).await;
    let queued = detached_run(
        &fx,
        other.id(),
        vec!["cargo".into(), "test".into(), "-p".into(), "pkg".into()],
    )
    .await;
    let run_id = running.id().to_string();
    let queued_id = queued.id().to_string();
    for (tool, id) in [
        ("command_status", run_id.as_str()),
        ("command_output", run_id.as_str()),
        ("kill_command", run_id.as_str()),
        ("cancel_command", queued_id.as_str()),
    ] {
        hide(
            &fx,
            tool,
            &format!(r#"{{"id":"{id}"}}"#),
            &format!(r#"{{"id":"{MISSING}"}}"#),
            id,
        )
        .await;
    }
    let still = fx
        .commands
        .get(ProjectScope::Owner, running.id())
        .expect("owner");
    assert!(matches!(
        still.status(),
        kas_domain::CommandStatus::Running { .. }
    ));
    let queued_still = fx
        .commands
        .get(ProjectScope::Owner, queued.id())
        .expect("queued");
    assert!(matches!(
        queued_still.status(),
        kas_domain::CommandStatus::Queued { .. }
    ));
}

#[tokio::test]
async fn get_attachment_hides_foreign_id() {
    let fx = fixture("kas-mcp-scope-attach").await;
    let (_git, other) = create_other_project(&fx).await;
    let foreign = fx
        .app
        .attachments()
        .add_bytes(
            other.id(),
            "away.txt".into(),
            Some("text/plain".into()),
            b"nope".to_vec(),
        )
        .await
        .expect("store");
    let hidden = call_worker_tool(
        &fx,
        "get_attachment",
        &format!(r#"{{"id":"{}"}}"#, foreign.id()),
    )
    .await;
    let missing =
        call_worker_tool(&fx, "get_attachment", &format!(r#"{{"id":"{MISSING}"}}"#)).await;
    super::common::hide::assert_hidden(&hidden, &missing, &foreign.id().to_string(), MISSING);
    fx.app
        .attachments()
        .get(ProjectScope::Owner, foreign.id())
        .await
        .expect("still stored");
}

#[tokio::test]
async fn upsert_plan_node_hides_foreign_repo_and_decision() {
    let fx = fixture("kas-mcp-scope-plan").await;
    let product = call_coord_tool(
        &fx,
        "upsert_plan_node",
        r#"{"kind":"product","title":"ScopeProduct"}"#,
    )
    .await;
    assert!(product.contains("id="), "{product}");
    let (_git, other) = create_other_project(&fx).await;
    let repo = other.repos().first().expect("repo").id().to_string();
    let parent = product_id(&fx).await;
    hide(
        &fx,
        "upsert_plan_node",
        &format!(r#"{{"kind":"area","title":"Core","parent":"{parent}","repo":"{repo}"}}"#),
        &format!(r#"{{"kind":"area","title":"Core","parent":"{parent}","repo":"{MISSING}"}}"#),
        &repo,
    )
    .await;
    let foreign = remember_away(
        &fx,
        other.id(),
        MemoryKind::Decision,
        "PlanAway",
        "foreign plan decision",
    )
    .await;
    hide(
        &fx,
        "upsert_plan_node",
        &format!(
            r#"{{"kind":"area","title":"Decide","parent":"{parent}","decisions":["{}"]}}"#,
            foreign.id()
        ),
        &format!(
            r#"{{"kind":"area","title":"Decide","parent":"{parent}","decisions":["{MISSING}"]}}"#
        ),
        &foreign.id().to_string(),
    )
    .await;
    let overview = fx
        .app
        .plan()
        .expect("plan")
        .overview(fx.project_id, None)
        .await
        .expect("overview");
    assert!(
        overview
            .nodes
            .iter()
            .all(|view| view.node.title() != "Core")
    );
}

async fn remember_away(
    fx: &super::common::fixture::Fixture,
    project: kas_domain::ProjectId,
    kind: MemoryKind,
    title: &str,
    body: &str,
) -> kas_domain::MemoryRecord {
    fx.app
        .memory()
        .remember(
            project,
            Sender::User,
            NewRecord {
                body: body.into(),
                title: title.into(),
                kind,
                tags: Vec::new(),
                links: Vec::new(),
            },
        )
        .await
        .expect("record")
}

async fn product_id(fx: &super::common::fixture::Fixture) -> String {
    fx.app
        .plan()
        .expect("plan")
        .overview(fx.project_id, None)
        .await
        .expect("overview")
        .nodes
        .iter()
        .find(|view| view.node.title() == "ScopeProduct")
        .expect("product")
        .node
        .id()
        .to_string()
}

async fn detached_run(
    fx: &super::common::fixture::Fixture,
    project: kas_domain::ProjectId,
    argv: Vec<String>,
) -> kas_domain::CommandRun {
    fx.commands
        .run(RunCommandRequest {
            wait: WaitMode::Detached,
            class: Some(CommandClass::Test),
            cwd: None,
            agent: None,
            argv,
            project,
            env: Vec::new(),
            secrets: kas_app::ResolvedSecrets::empty(),
            task: None,
            description: None,
        })
        .await
        .expect("run")
}
