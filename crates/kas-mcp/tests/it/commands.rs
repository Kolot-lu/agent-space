//! MCP command-queue tools: access rules and coordinator-only surface.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::common::LIST_BODY;
use crate::common::fixture::{Fixture, fixture};
use crate::common::http::{call_coord_tool, post_ok, router_for, tool_names, tool_text};
use kas_app::testing::FakeProcessScript;
use kas_app::{CommandLimits, RunCommandRequest};
use kas_domain::{CommandClass, WaitMode};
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

async fn call_worker_tool(fx: &Fixture, name: &str, args: &str) -> String {
    let router = router_for(fx, ToolsetKind::Worker);
    let body = format!(
        r#"{{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{{"name":"{name}","arguments":{args}}}}}"#
    );
    tool_text(&post_ok(router, "tok-worker", &body).await)
}

#[tokio::test]
async fn worker_sees_own_run_other_id_not_found() {
    let fx = fixture("kas-mcp-commands-wt").await;
    fx.command_runner.push_script(long_script());
    fx.command_runner.push_script(long_script());

    let own = call_worker_tool(
        &fx,
        "run_command",
        r#"{"argv":["echo","hi"],"class":"other","wait":"detached"}"#,
    )
    .await;
    assert!(own.contains("id="), "{own}");
    let own_id = own
        .split_whitespace()
        .find_map(|part| part.strip_prefix("id="))
        .expect("id");

    let listed = call_worker_tool(&fx, "list_commands", r#"{"finished":false}"#).await;
    assert!(listed.contains(own_id), "{listed}");

    let other = fx
        .commands
        .run(RunCommandRequest {
            project: fx.project_id,
            agent: Some(fx.coord_id),
            argv: vec!["echo".into(), "coord".into()],
            cwd: None,
            class: Some(CommandClass::Other),
            wait: WaitMode::Detached,
            env: Vec::new(),
            secrets: kas_app::ResolvedSecrets::empty(),
        })
        .await
        .expect("coord run");
    let other_status = call_worker_tool(
        &fx,
        "command_status",
        &format!(r#"{{"id":"{}"}}"#, other.id()),
    )
    .await;
    assert!(
        other_status.contains("not found"),
        "worker must not see another agent's run: {other_status}"
    );

    let status = call_worker_tool(&fx, "command_status", &format!(r#"{{"id":"{own_id}"}}"#)).await;
    assert!(!status.contains("not found"), "{status}");
}

#[tokio::test]
async fn coordinator_sees_both_and_can_cancel_move_set_limits() {
    let fx = fixture("kas-mcp-commands-coord-wt").await;
    fx.commands
        .set_limits(CommandLimits {
            heavy_cap: 1,
            ..CommandLimits::default()
        })
        .await
        .expect("set limits");
    fx.command_runner.push_script(long_script());
    fx.command_runner.push_script(long_script());

    let first = call_coord_tool(
        &fx,
        "run_command",
        r#"{"argv":["cargo","test"],"class":"test","wait":"detached"}"#,
    )
    .await;
    let second = call_coord_tool(
        &fx,
        "run_command",
        r#"{"argv":["cargo","test","-p","x"],"class":"test","wait":"detached"}"#,
    )
    .await;
    let queued_id = second
        .split_whitespace()
        .find_map(|part| part.strip_prefix("id="))
        .expect("queued id");
    assert!(second.contains("queued"), "{second}");
    assert!(first.contains("id="), "{first}");

    let listed = call_coord_tool(&fx, "list_commands", r#"{"finished":false}"#).await;
    assert!(listed.contains(queued_id), "{listed}");

    let moved = call_coord_tool(
        &fx,
        "move_command_to_front",
        &format!(r#"{{"id":"{queued_id}"}}"#),
    )
    .await;
    assert!(moved.contains("moved"), "{moved}");

    let cancelled =
        call_coord_tool(&fx, "cancel_command", &format!(r#"{{"id":"{queued_id}"}}"#)).await;
    assert!(cancelled.contains("cancelled"), "{cancelled}");

    let limits = call_coord_tool(
        &fx,
        "set_command_limits",
        r#"{"heavy_cap":3,"min_ram_available_percent":10,"max_cpu_percent":95}"#,
    )
    .await;
    assert!(
        limits.contains("heavy=0/3") || limits.contains("heavy=1/3"),
        "{limits}"
    );
}

#[tokio::test]
async fn coordinator_sets_memory_policy_worker_cannot() {
    let fx = fixture("kas-mcp-commands-policy-wt").await;
    let set = call_coord_tool(
        &fx,
        "set_command_limits",
        r#"{"act_ram_percent":96,"memory_policy":"auto"}"#,
    )
    .await;
    assert!(set.contains("heavy="), "{set}");
    let (_, _, limits) = fx.commands.load();
    assert_eq!(limits.act_ram_percent, 96);
    assert_eq!(limits.memory_policy, kas_app::MemoryPolicy::Auto);
    let router = router_for(&fx, ToolsetKind::Worker);
    let listed = post_ok(router, "tok-worker", LIST_BODY).await;
    assert!(
        !tool_names(&listed)
            .iter()
            .any(|n| n == "set_command_limits"),
        "worker must not see set_command_limits"
    );
}

#[tokio::test]
async fn worker_tools_list_omits_coordinator_command_controls() {
    let fx = fixture("kas-mcp-commands-surface-wt").await;
    let router = router_for(&fx, ToolsetKind::Worker);
    let listed = post_ok(router, "tok-worker", LIST_BODY).await;
    let names = tool_names(&listed);
    assert!(names.iter().any(|n| n == "run_command"), "{names:?}");
    assert!(names.iter().any(|n| n == "get_system_load"), "{names:?}");
    assert!(!names.iter().any(|n| n == "cancel_command"), "{names:?}");
    assert!(
        !names.iter().any(|n| n == "move_command_to_front"),
        "{names:?}"
    );
    assert!(
        !names.iter().any(|n| n == "set_command_limits"),
        "{names:?}"
    );
}

#[tokio::test]
async fn get_system_load_includes_profile_line() {
    let fx = fixture("kas-mcp-commands-load-wt").await;
    let text = call_coord_tool(&fx, "get_system_load", "{}").await;
    assert!(text.contains("profile: personal (detected)"), "{text}");
    assert!(text.contains("heavy cap"), "{text}");
    assert!(text.contains("background:"), "{text}");
}
