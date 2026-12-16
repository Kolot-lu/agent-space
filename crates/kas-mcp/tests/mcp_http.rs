//! HTTP tests for kas-mcp auth and toolsets.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{
    Fixture, INIT_BODY, LIST_BODY, combined_router, fixture, post_json, post_ok, router_for,
    tool_names, tool_text, tools_array,
};
use kas_app::AppEvent;
use kas_app::testing::{sample_model, write_bare_git_dir};
use kas_domain::{AgentKind, AgentName, PermissionMode, ProjectName, RoleName};
use kas_mcp::ToolsetKind;
use serde_json::Value;
use std::collections::HashSet;
use std::sync::Arc;

#[tokio::test]
async fn missing_token_is_401() {
    let fx = fixture("kas-mcp-http-wt").await;
    let router = router_for(&fx, ToolsetKind::Coordinator);
    let (status, _) = post_json(router, None, INIT_BODY).await;
    assert_eq!(status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn unknown_token_is_401() {
    let fx = fixture("kas-mcp-http-wt").await;
    let router = router_for(&fx, ToolsetKind::Coordinator);
    let (status, _) = post_json(router, Some("tok-eve"), INIT_BODY).await;
    assert_eq!(status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn coordinator_lists_tools_and_whoami() {
    let fx = fixture("kas-mcp-http-wt").await;
    let coord_id = fx.coord_id;
    let router = router_for(&fx, ToolsetKind::Coordinator);
    let _init = post_ok(router.clone(), "tok-coord", INIT_BODY).await;
    let listed = post_ok(router.clone(), "tok-coord", LIST_BODY).await;
    let names = tool_names(&listed);
    assert!(names.iter().any(|n| n == "spawn_agent"), "{names:?}");
    assert!(names.iter().any(|n| n == "list_agents"));
    assert!(names.iter().any(|n| n == "whoami"));
    let whoami = post_ok(
        router,
        "tok-coord",
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"whoami","arguments":{}}}"#,
    )
    .await;
    let text = tool_text(&whoami);
    assert!(text.contains(&coord_id.to_string()), "{text}");
    assert!(text.contains("toolset=coordinator"), "{text}");
}

#[tokio::test]
async fn worker_tools_list_omits_spawn_agent() {
    let fx = fixture("kas-mcp-http-wt").await;
    let router = router_for(&fx, ToolsetKind::Worker);
    let listed = post_ok(router, "tok-worker", LIST_BODY).await;
    let names = tool_names(&listed);
    assert!(!names.iter().any(|n| n == "spawn_agent"), "{names:?}");
    assert!(names.iter().any(|n| n == "get_my_task"));
}

#[tokio::test]
async fn list_agents_calls_through_fakes() {
    let fx = fixture("kas-mcp-http-wt").await;
    let worker_id = fx.worker_id;
    let router = router_for(&fx, ToolsetKind::Coordinator);
    let result = post_ok(
        router,
        "tok-coord",
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"list_agents","arguments":{}}}"#,
    )
    .await;
    let text = tool_text(&result);
    assert!(
        text.contains(&worker_id.to_string()) || text.contains("worker"),
        "{text}"
    );
}

/// Every tool must have a unique name and an object-root `inputSchema`.
fn assert_toolset_shape(tools: &[Value]) {
    assert!(
        !tools.is_empty(),
        "tools/list must return at least one tool"
    );
    let mut names = HashSet::new();
    for tool in tools {
        let name = tool.get("name").and_then(Value::as_str).expect("tool name");
        assert!(
            names.insert(name.to_owned()),
            "duplicate tool name `{name}`"
        );
        let schema = tool.get("inputSchema").expect("inputSchema present");
        assert_eq!(
            schema.get("type"),
            Some(&Value::String("object".into())),
            "tool `{name}` inputSchema root must be type object, got {schema}"
        );
        assert!(
            schema.get("$ref").is_none(),
            "tool `{name}` inputSchema must not use a root $ref: {schema}"
        );
        assert!(
            schema.get("oneOf").is_none() && schema.get("anyOf").is_none(),
            "tool `{name}` inputSchema must not use root oneOf/anyOf: {schema}"
        );
    }
}

async fn assert_tools_list_shape(router: axum::Router, token: &str) {
    let _ = post_ok(router.clone(), token, INIT_BODY).await;
    let listed = post_ok(router, token, LIST_BODY).await;
    assert_toolset_shape(tools_array(&listed));
}

#[tokio::test]
async fn coordinator_tools_list_has_unique_object_schemas() {
    let fx = fixture("kas-mcp-http-wt").await;
    assert_tools_list_shape(router_for(&fx, ToolsetKind::Coordinator), "tok-coord").await;
}

#[tokio::test]
async fn worker_tools_list_has_unique_object_schemas() {
    let fx = fixture("kas-mcp-http-wt").await;
    assert_tools_list_shape(router_for(&fx, ToolsetKind::Worker), "tok-worker").await;
}

#[tokio::test]
async fn combined_tools_list_has_unique_object_schemas() {
    let fx = fixture("kas-mcp-http-wt").await;
    assert_tools_list_shape(combined_router(&fx), "tok-coord").await;
}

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
        Some(common::settings_model("fake", "resolved-worker"))
    );
}

async fn call_tool(fx: &Fixture, name: &str, args: &str) -> String {
    let router = router_for(fx, ToolsetKind::Coordinator);
    let body = format!(
        r#"{{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{{"name":"{name}","arguments":{args}}}}}"#
    );
    tool_text(&post_ok(router, "tok-coord", &body).await)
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
async fn foreign_agent_ids_are_not_found() {
    let fx = fixture("kas-mcp-http-wt").await;
    let other_git = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(other_git.path(), "main");
    let other_project = fx
        .app
        .projects()
        .create(kas_app::NewProject {
            name: ProjectName::new("Other").unwrap(),
            root: other_git.path().to_path_buf(),
            description: None,
            icon: kas_domain::ProjectIcon::Monogram,
        })
        .await
        .unwrap();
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
