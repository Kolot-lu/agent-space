//! MCP HTTP tests: project identity, spawn, models and permissions.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::support::call_tool;
use crate::common::fixture::{create_other_project, fixture, register_catalog, settings_model};
use crate::common::http::{post_ok, router_for, tool_names, tool_text};
use crate::common::{INIT_BODY, LIST_BODY};
use kas_app::AppEvent;
use kas_app::testing::sample_model;
use kas_domain::{AgentKind, AgentName, PermissionMode, RoleName};
use kas_mcp::ToolsetKind;
use std::sync::Arc;

#[tokio::test]
async fn get_and_update_project_identity() {
    let fx = fixture("kas-mcp-http-wt").await;
    let router = router_for(&fx, ToolsetKind::Coordinator);
    let got = post_ok(
        router.clone(),
        "tok-coord",
        r#"{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"get_project","arguments":{}}}"#,
    )
    .await;
    let text = tool_text(&got);
    assert!(text.contains("name=Demo"), "{text}");
    assert!(
        text.contains("coordinator_can_edit_identity=true"),
        "{text}"
    );
    assert!(text.contains("roles="), "{text}");
    assert!(text.contains("(primary)"), "{text}");
    let settings = post_ok(
        router.clone(),
        "tok-coord",
        r#"{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"get_project_settings","arguments":{"section":"repos"}}}"#,
    )
    .await;
    let settings_text = tool_text(&settings);
    assert!(settings_text.contains("roles="), "{settings_text}");
    assert!(settings_text.contains("(primary)"), "{settings_text}");
    let updated = post_ok(
        router.clone(),
        "tok-coord",
        r#"{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"update_project","arguments":{"name":"Renamed","description":"hi","icon_emoji":"🚀","icon_color":"blue"}}}"#,
    )
    .await;
    let text = tool_text(&updated);
    assert!(text.contains("updated name=Renamed"), "{text}");
    assert!(text.contains("user can undo"), "{text}");
    assert!(
        fx.bus
            .published()
            .iter()
            .any(|e| matches!(e, AppEvent::ProjectIdentityChangedByCoordinator { .. }))
    );
    fx.app
        .projects()
        .set_coordinator_can_edit_identity(fx.project_id, false)
        .await
        .unwrap();
    let blocked = post_ok(
        router,
        "tok-coord",
        r#"{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"update_project","arguments":{"name":"Renamed","description":"hi","icon_emoji":"🚀","icon_color":"blue"}}}"#,
    )
    .await;
    let text = tool_text(&blocked);
    assert!(
        text.contains("The user turned off coordinator edits for name, icon and description."),
        "{text}"
    );
}

#[tokio::test]
async fn spawn_agent_without_model_uses_settings_resolver() {
    let fx = fixture("kas-mcp-http-wt").await;
    let project_id = fx.project_id;
    let settings = Arc::clone(&fx.settings);
    let agents = Arc::clone(&fx.agents);
    let router = router_for(&fx, ToolsetKind::Coordinator);
    let result = post_ok(
        router,
        "tok-coord",
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"spawn_agent","arguments":{"name":"resolved","role":"core"}}}"#,
    )
    .await;
    let text = tool_text(&result);
    assert!(text.contains("spawned resolved"), "{text}");
    let listed = agents.list(project_id).await.unwrap();
    let spawned = listed
        .iter()
        .find(|agent| agent.name().as_str() == "resolved")
        .expect("spawned agent");
    assert_eq!(spawned.model().provider.as_str(), "fake");
    assert_eq!(spawned.model().model.as_str(), "resolved-worker");
    assert_eq!(
        settings.last_used(project_id),
        Some(settings_model("fake", "resolved-worker"))
    );
}

#[tokio::test]
async fn set_role_model_changes_get_model_settings() {
    let fx = fixture("kas-mcp-http-wt").await;
    let before = call_tool(&fx, "get_model_settings", "{}").await;
    assert!(
        !before.contains("role core provider=fake model=role-model"),
        "before={before}"
    );
    let set = call_tool(
        &fx,
        "set_role_model",
        r#"{"role":"core","provider":"fake","model":"role-model"}"#,
    )
    .await;
    assert!(
        set.contains("role core provider=fake model=role-model"),
        "set={set}"
    );
    let after = call_tool(&fx, "get_model_settings", "{}").await;
    assert!(
        after.contains("role core provider=fake model=role-model"),
        "after={after}"
    );
}

#[tokio::test]
async fn set_permission_mode_respects_coordinator_cap() {
    let fx = fixture("kas-mcp-http-wt").await;
    let worker = fx.worker_id.to_string();
    let lower = call_tool(
        &fx,
        "set_permission_mode",
        &format!(r#"{{"agent":"{worker}","mode":"manual"}}"#),
    )
    .await;
    assert!(lower.contains("permission_mode=manual"), "{lower}");
    let equal = call_tool(
        &fx,
        "set_permission_mode",
        &format!(r#"{{"agent":"{worker}","mode":"manual"}}"#),
    )
    .await;
    assert!(equal.contains("permission_mode=manual"), "{equal}");
    let higher = call_tool(
        &fx,
        "set_permission_mode",
        &format!(r#"{{"agent":"{worker}","mode":"auto"}}"#),
    )
    .await;
    assert!(
        higher.contains("above the coordinator's cap (manual)"),
        "{higher}"
    );
    let coord = call_tool(
        &fx,
        "set_permission_mode",
        &format!(r#"{{"agent":"{}","mode":"manual"}}"#, fx.coord_id),
    )
    .await;
    assert!(coord.contains("only applies to worker agents"), "{coord}");
}

#[tokio::test]
async fn set_agent_model_switches_a_running_worker() {
    let fx = fixture("kas-mcp-http-wt").await;
    register_catalog(&fx.connector, "claude", &["opus", "sonnet"]);
    let worker = fx.worker_id.to_string();
    let ok = call_tool(
        &fx,
        "set_agent_model",
        &format!(r#"{{"agent":"{worker}","model":"sonnet"}}"#),
    )
    .await;
    assert!(
        ok.contains("model=sonnet") && ok.contains("applied live"),
        "{ok}"
    );
    let session = fx.connector.session(fx.worker_id).expect("live session");
    assert_eq!(session.record().models.len(), 1);
    assert_eq!(session.record().models[0].model.as_str(), "sonnet");
    let unknown = call_tool(
        &fx,
        "set_agent_model",
        &format!(r#"{{"agent":"{worker}","model":"nope"}}"#),
    )
    .await;
    assert!(unknown.contains("unknown model"), "{unknown}");
    let coord = call_tool(
        &fx,
        "set_agent_model",
        &format!(r#"{{"agent":"{}","model":"opus"}}"#, fx.coord_id),
    )
    .await;
    assert!(coord.contains("only applies to worker agents"), "{coord}");
}

#[tokio::test]
async fn set_agent_model_is_not_a_worker_tool() {
    let fx = fixture("kas-mcp-http-wt").await;
    let router = router_for(&fx, ToolsetKind::Worker);
    let _ = post_ok(router.clone(), "tok-worker", INIT_BODY).await;
    let listed = post_ok(router, "tok-worker", LIST_BODY).await;
    assert!(
        !tool_names(&listed)
            .iter()
            .any(|name| name == "set_agent_model")
    );
}

#[tokio::test]
async fn foreign_agent_ids_are_not_found() {
    let fx = fixture("kas-mcp-http-wt").await;
    let (other_git, other_project) = create_other_project(&fx).await;
    let foreign = fx
        .agents
        .spawn(
            other_project.id(),
            AgentName::new("foreign").unwrap(),
            RoleName::new("core").unwrap(),
            AgentKind::Worker,
            sample_model(),
            PermissionMode::Manual,
        )
        .await
        .unwrap();
    let _keep = other_git;
    let text = call_tool(
        &fx,
        "set_permission_mode",
        &format!(r#"{{"agent":"{}","mode":"manual"}}"#, foreign.id()),
    )
    .await;
    assert!(text.contains("not found"), "{text}");
    let output = call_tool(
        &fx,
        "get_agent_output",
        &format!(r#"{{"agent":"{}"}}"#, foreign.id()),
    )
    .await;
    assert!(output.contains("not found"), "{output}");
}

#[tokio::test]
async fn new_parity_tools_are_listed() {
    let fx = fixture("kas-mcp-http-wt").await;
    let router = router_for(&fx, ToolsetKind::Coordinator);
    let _ = post_ok(router.clone(), "tok-coord", INIT_BODY).await;
    let listed = post_ok(router, "tok-coord", LIST_BODY).await;
    let names = tool_names(&listed);
    for name in [
        "undo_project_identity",
        "rescan_project",
        "set_project_isolation",
        "get_agent_output",
        "set_permission_mode",
        "list_messages",
        "list_providers",
        "list_models",
        "get_model_settings",
        "set_project_models",
        "set_role_model",
    ] {
        assert!(
            names.iter().any(|n| n == name),
            "missing {name} in {names:?}"
        );
    }
}
