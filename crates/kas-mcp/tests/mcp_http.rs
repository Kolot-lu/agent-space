//! HTTP tests for kas-mcp auth and toolsets.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use kas_app::testing::{
    FakeConnector, FakeSettingsRepo, FakeWorkspace, RecordingDeliverer, RecordingEventBus,
    memory_deps, sample_model, write_bare_git_dir,
};
use kas_app::{AgentService, MailboxService, MessageDeliverer, ProjectService, SettingsService};
use kas_domain::{
    AgentId, AgentKind, AgentName, ModelChoice, ModelDefaults, ModelId, PermissionMode,
    ProjectName, ProviderId, RoleName,
};
use kas_mcp::{McpApp, McpCaller, McpSurface, TokenRegistry, ToolsetKind};
use rmcp::transport::StreamableHttpServerConfig;
use serde_json::Value;
use std::collections::HashSet;
use std::sync::Arc;
use tower::ServiceExt;

const INIT_BODY: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#;

struct Fixture {
    tokens: Arc<TokenRegistry>,
    app: McpApp,
    agents: Arc<AgentService>,
    settings: Arc<SettingsService>,
    bus: Arc<RecordingEventBus>,
    project_id: kas_domain::ProjectId,
    coord_id: AgentId,
    worker_id: AgentId,
    _git: tempfile::TempDir,
}

fn settings_model(provider: &str, model: &str) -> ModelChoice {
    ModelChoice {
        provider: ProviderId::new(provider).unwrap(),
        model: ModelId::new(model).unwrap(),
        reasoning_effort: None,
    }
}

async fn fixture() -> Fixture {
    let bus = Arc::new(RecordingEventBus::new());
    let connector = Arc::new(FakeConnector::new());
    let workspace_root = std::env::temp_dir().join("kas-mcp-http-wt");
    let workspace = Arc::new(FakeWorkspace::new(workspace_root));
    let deps = memory_deps(
        Arc::clone(&bus) as Arc<dyn kas_app::EventBus>,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        workspace as Arc<dyn kas_app::Workspace>,
    );
    let deliverer = Arc::new(RecordingDeliverer::new()) as Arc<dyn MessageDeliverer>;
    let mailbox = Arc::new(MailboxService::new(deps.clone(), deliverer));
    let agents = Arc::new(AgentService::new(deps.clone(), Arc::clone(&mailbox)));
    let agents_for_app = Arc::clone(&agents);

    let git = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(git.path(), "main");
    let projects = ProjectService::new(deps.clone());
    let project = projects
        .create(kas_app::NewProject {
            name: ProjectName::new("Demo").unwrap(),
            root: git.path().to_path_buf(),
            description: None,
            icon: kas_domain::ProjectIcon::Monogram,
        })
        .await
        .unwrap();

    let coord = agents
        .spawn(
            project.id(),
            AgentName::new("coord").unwrap(),
            RoleName::new("lead").unwrap(),
            AgentKind::Coordinator,
            sample_model(),
            PermissionMode::Manual,
        )
        .await
        .unwrap();
    let worker = agents
        .spawn(
            project.id(),
            AgentName::new("worker").unwrap(),
            RoleName::new("core").unwrap(),
            AgentKind::Worker,
            sample_model(),
            PermissionMode::Manual,
        )
        .await
        .unwrap();

    let tokens = Arc::new(TokenRegistry::new());
    tokens
        .insert(
            "tok-coord",
            McpCaller {
                agent_id: coord.id(),
                project_id: project.id(),
                toolset: ToolsetKind::Coordinator,
            },
        )
        .unwrap();
    tokens
        .insert(
            "tok-worker",
            McpCaller {
                agent_id: worker.id(),
                project_id: project.id(),
                toolset: ToolsetKind::Worker,
            },
        )
        .unwrap();

    let settings = Arc::new(
        SettingsService::load(
            Arc::new(FakeSettingsRepo::new()),
            Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
            ModelDefaults {
                coordinator: settings_model("claude", "opus"),
                worker: settings_model("fake", "resolved-worker"),
            },
        )
        .await
        .expect("load settings"),
    );
    let app = McpApp::new(deps, agents_for_app, mailbox, Arc::clone(&settings));
    Fixture {
        tokens,
        app,
        agents,
        settings,
        bus,
        project_id: project.id(),
        coord_id: coord.id(),
        worker_id: worker.id(),
        _git: git,
    }
}

fn json_config() -> StreamableHttpServerConfig {
    StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_sse_keep_alive(None)
}

fn router_for(fx: &Fixture, kind: ToolsetKind) -> axum::Router {
    McpSurface::new(Arc::clone(&fx.tokens), fx.app.clone())
        .with_config(json_config())
        .into_router_for(kind)
}

fn combined_router(fx: &Fixture) -> axum::Router {
    McpSurface::new(Arc::clone(&fx.tokens), fx.app.clone())
        .with_config(json_config())
        .into_router()
}

async fn post_ok(router: axum::Router, token: &str, body: &str) -> Value {
    let (status, value) = post_json(router, Some(token), body).await;
    assert_eq!(status, StatusCode::OK, "{value}");
    value
}

async fn post_json(router: axum::Router, token: Option<&str>, body: &str) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method("POST")
        .uri("http://127.0.0.1/mcp")
        .header(header::HOST, "127.0.0.1")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json, text/event-stream");
    if let Some(token) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let request = builder.body(Body::from(body.to_owned())).unwrap();
    let response = router.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or(Value::String(String::from_utf8_lossy(&bytes).into_owned()))
    };
    (status, value)
}

#[tokio::test]
async fn missing_token_is_401() {
    let fx = fixture().await;
    let router = router_for(&fx, ToolsetKind::Coordinator);
    let (status, _) = post_json(router, None, INIT_BODY).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn unknown_token_is_401() {
    let fx = fixture().await;
    let router = router_for(&fx, ToolsetKind::Coordinator);
    let (status, _) = post_json(router, Some("tok-eve"), INIT_BODY).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn coordinator_lists_tools_and_whoami() {
    let fx = fixture().await;
    let coord_id = fx.coord_id;
    let router = router_for(&fx, ToolsetKind::Coordinator);

    let _init = post_ok(router.clone(), "tok-coord", INIT_BODY).await;

    let list_body = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#;
    let listed = post_ok(router.clone(), "tok-coord", list_body).await;
    let names = tool_names(&listed);
    assert!(
        names.iter().any(|n| n == "spawn_agent"),
        "missing spawn_agent in {names:?}"
    );
    assert!(names.iter().any(|n| n == "list_agents"));
    assert!(names.iter().any(|n| n == "whoami"));

    let whoami_body = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"whoami","arguments":{}}}"#;
    let whoami = post_ok(router, "tok-coord", whoami_body).await;
    let text = tool_text(&whoami);
    assert!(text.contains(&coord_id.to_string()), "whoami text={text}");
    assert!(text.contains("toolset=coordinator"), "whoami text={text}");
}

#[tokio::test]
async fn worker_tools_list_omits_spawn_agent() {
    let fx = fixture().await;
    let router = router_for(&fx, ToolsetKind::Worker);
    let list_body = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#;
    let listed = post_ok(router, "tok-worker", list_body).await;
    let names = tool_names(&listed);
    assert!(
        !names.iter().any(|n| n == "spawn_agent"),
        "worker must not list spawn_agent: {names:?}"
    );
    assert!(names.iter().any(|n| n == "get_my_task"));
}

#[tokio::test]
async fn list_agents_calls_through_fakes() {
    let fx = fixture().await;
    let worker_id = fx.worker_id;
    let router = router_for(&fx, ToolsetKind::Coordinator);
    let call = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"list_agents","arguments":{}}}"#;
    let result = post_ok(router, "tok-coord", call).await;
    let text = tool_text(&result);
    assert!(
        text.contains(&worker_id.to_string()) || text.contains("worker"),
        "list_agents text={text}"
    );
}

fn tool_names(response: &Value) -> Vec<String> {
    response
        .pointer("/result/tools")
        .and_then(|tools| tools.as_array())
        .map_or_default(|tools| {
            tools
                .iter()
                .filter_map(|tool| tool.get("name")?.as_str().map(str::to_owned))
                .collect()
        })
}

fn tools_array(response: &Value) -> &[Value] {
    response
        .pointer("/result/tools")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// Every tool must have a unique name and an object-root `inputSchema` (Claude rejects `{}`).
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
        assert!(
            tool.get("inputSchema").is_some(),
            "tool `{name}` missing inputSchema"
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

fn tool_text(response: &Value) -> String {
    response
        .pointer("/result/content")
        .and_then(|content| content.as_array())
        .into_iter()
        .flatten()
        .filter_map(|block| block.get("text")?.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

#[tokio::test]
async fn get_and_update_project_identity() {
    use kas_app::AppEvent;

    let fx = fixture().await;
    let router = router_for(&fx, ToolsetKind::Coordinator);
    let get = r#"{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"get_project","arguments":{}}}"#;
    let got = post_ok(router.clone(), "tok-coord", get).await;
    let text = tool_text(&got);
    assert!(text.contains("name=Demo"), "{text}");
    assert!(
        text.contains("coordinator_can_edit_identity=true"),
        "{text}"
    );

    let update = r#"{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"update_project","arguments":{"name":"Renamed","description":"hi","icon_emoji":"🚀","icon_color":"blue"}}}"#;
    let updated = post_ok(router.clone(), "tok-coord", update).await;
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
    let blocked = post_ok(router, "tok-coord", update).await;
    let text = tool_text(&blocked);
    assert!(text.contains("coordinator editing is turned off"), "{text}");
}

const LIST_BODY: &str = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#;

async fn assert_tools_list_shape(router: axum::Router, token: &str) {
    let _ = post_ok(router.clone(), token, INIT_BODY).await;
    let listed = post_ok(router, token, LIST_BODY).await;
    assert_toolset_shape(tools_array(&listed));
}

#[tokio::test]
async fn coordinator_tools_list_has_unique_object_schemas() {
    let fx = fixture().await;
    assert_tools_list_shape(router_for(&fx, ToolsetKind::Coordinator), "tok-coord").await;
}

#[tokio::test]
async fn worker_tools_list_has_unique_object_schemas() {
    let fx = fixture().await;
    assert_tools_list_shape(router_for(&fx, ToolsetKind::Worker), "tok-worker").await;
}

#[tokio::test]
async fn combined_tools_list_has_unique_object_schemas() {
    let fx = fixture().await;
    assert_tools_list_shape(combined_router(&fx), "tok-coord").await;
}

#[tokio::test]
async fn spawn_agent_without_model_uses_settings_resolver() {
    let fx = fixture().await;
    let project_id = fx.project_id;
    let settings = Arc::clone(&fx.settings);
    let agents = Arc::clone(&fx.agents);
    let router = router_for(&fx, ToolsetKind::Coordinator);
    let call = r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"spawn_agent","arguments":{"name":"resolved","role":"core"}}}"#;
    let result = post_ok(router, "tok-coord", call).await;
    let text = tool_text(&result);
    assert!(text.contains("spawned resolved"), "spawn text={text}");
    assert!(
        !text.contains("default"),
        "must not invent default model id: {text}"
    );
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
