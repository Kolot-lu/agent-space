//! Shared helpers for command-queue MCP integration tests.

#![allow(clippy::expect_used, clippy::unwrap_used, dead_code)]

use super::fixture::Fixture;
use super::http::{post_ok, router_for};
use kas_app::testing::FakeProcessScript;
use kas_app::{ResolvedSecrets, RunCommandRequest};
use kas_domain::{CommandClass, CommandRun, WaitMode};
use kas_mcp::ToolsetKind;
use std::time::Duration;

pub(crate) fn long_script() -> FakeProcessScript {
    FakeProcessScript {
        lines: vec!["out".into()],
        exit_code: 0,
        delay: Some(Duration::from_secs(60)),
        rss_bytes: Some(256),
        pid: Some(7),
    }
}

pub(crate) fn parse_run_id(text: &str) -> &str {
    text.split_whitespace()
        .find_map(|part| part.strip_prefix("id="))
        .expect("id")
}

pub(crate) async fn run_detached_as_coord(fx: &Fixture, line: &str) -> CommandRun {
    fx.command_runner.push_script(FakeProcessScript {
        lines: vec![line.into()],
        exit_code: 0,
        delay: None,
        rss_bytes: None,
        pid: Some(9),
    });
    fx.commands
        .run(RunCommandRequest {
            project: fx.project_id,
            agent: Some(fx.coord_id),
            argv: vec!["echo".into(), "coord".into()],
            cwd: None,
            class: Some(CommandClass::Other),
            wait: WaitMode::Detached,
            env: Vec::new(),
            secrets: ResolvedSecrets::empty(),
            task: None,
            description: None,
        })
        .await
        .expect("coord run")
}

pub(crate) async fn await_finished(fx: &Fixture, run: &CommandRun) {
    for _ in 0..50 {
        if run.status().is_finished() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
        let _ = fx.commands.get(kas_app::ProjectScope::Owner, run.id());
    }
}

pub(crate) async fn worker_tool_names(fx: &Fixture) -> Vec<String> {
    use super::LIST_BODY;
    use super::http::tool_names;
    let router = router_for(fx, ToolsetKind::Worker);
    let listed = post_ok(router, "tok-worker", LIST_BODY).await;
    tool_names(&listed)
}
