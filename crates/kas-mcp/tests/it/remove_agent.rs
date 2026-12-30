//! `remove_agent`: removes a worker at rest, and never one that would lose something.

#![allow(clippy::expect_used, clippy::panic)]

use crate::common::fixture::fixture;
use crate::common::http::call_coord_tool;
use kas_app::testing::FakeProcessScript;
use kas_app::{ProjectScope, ResolvedSecrets, RunCommandRequest};
use kas_domain::{CommandClass, WaitMode};

#[tokio::test]
async fn remove_agent_refuses_a_busy_worker_and_leaves_running_commands_to_the_user() {
    let fx = fixture("kas-mcp-remove-agent").await;
    let agent = format!(r#"{{"agent":"{}"}}"#, fx.worker_id);

    let busy = call_coord_tool(&fx, "remove_agent", &agent).await;
    assert!(busy.contains("stop it first"), "unexpected: {busy}");

    fx.command_runner.push_script(FakeProcessScript::hanging(1));
    fx.commands
        .run(RunCommandRequest {
            project: fx.project_id,
            agent: Some(fx.worker_id),
            argv: vec!["cargo".into(), "test".into()],
            cwd: None,
            class: Some(CommandClass::Test),
            wait: WaitMode::Detached,
            env: Vec::new(),
            secrets: ResolvedSecrets::empty(),
            task: None,
            description: None,
        })
        .await
        .expect("run");
    call_coord_tool(&fx, "stop_agent", &agent).await;

    let kept = call_coord_tool(&fx, "remove_agent", &agent).await;
    assert!(
        kept.starts_with("nothing was removed"),
        "unexpected: {kept}"
    );
    assert!(kept.contains("cargo test"), "unexpected: {kept}");
    let worker = fx
        .agents
        .get(ProjectScope::Owner, fx.worker_id)
        .await
        .expect("get");
    assert!(!worker.is_removed());
}

#[tokio::test]
async fn remove_agent_removes_a_stopped_worker() {
    let fx = fixture("kas-mcp-remove-stopped").await;
    let agent = format!(r#"{{"agent":"{}"}}"#, fx.worker_id);
    call_coord_tool(&fx, "stop_agent", &agent).await;

    let text = call_coord_tool(&fx, "remove_agent", &agent).await;

    assert!(text.starts_with("removed"), "unexpected: {text}");
    let listed = fx.agents.list(fx.project_id).await.expect("list");
    assert_eq!(listed.iter().filter(|a| a.id() == fx.worker_id).count(), 0);
}
