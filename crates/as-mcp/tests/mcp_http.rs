//! HTTP tests for as-mcp auth and toolsets.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use as_app::testing::{
    FakeConnector, FakeWorkspace, RecordingDeliverer, RecordingEventBus, memory_deps, sample_model,
    write_bare_git_dir,
};
use as_app::{AgentService, MailboxService, MessageDeliverer, ProjectService};
use as_domain::{AgentId, AgentKind, AgentName, PermissionMode, ProjectName, RoleName};
use as_mcp::{McpApp, McpCaller, McpSurface, TokenRegistry, ToolsetKind};
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use rmcp::transport::StreamableHttpServerConfig;
use serde_json::Value;
use std::sync::Arc;
use tower::ServiceExt;

const INIT_BODY: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#;

struct Fixture {
    tokens: Arc<TokenRegistry>,
    app: McpApp,
    coord_id: AgentId,
    worker_id: AgentId,
    _git: tempfile::TempDir,
}

async fn fixture() -> Fixture {
    let bus = Arc::new(RecordingEventBus::new());
    let connector = Arc::new(FakeConnector::new());
    let workspace_root = std::env::temp_dir().join("as-mcp-http-wt");
    let workspace = Arc::new(FakeWorkspace::new(workspace_root));
    let deps = memory_deps(
        bus,
        Arc::clone(&connector) as Arc<dyn as_app::AgentConnector>,
        workspace as Arc<dyn as_app::Workspace>,
    );
    let deliverer = Arc::new(RecordingDeliverer::new()) as Arc<dyn MessageDeliverer>;
    let agents = Arc::new(AgentService::new(
        deps.clone(),
        MailboxService::new(deps.clone(), Arc::clone(&deliverer)),
    ));
    let mailbox = Arc::new(MailboxService::new(deps.clone(), deliverer));

    let git = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(git.path(), "main");
    let projects = ProjectService::new(deps.clone());
    let project = projects
        .create(ProjectName::new("Demo").unwrap(), git.path().to_path_buf())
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

    let app = McpApp::new(deps, agents, mailbox);
    Fixture {
        tokens,
        app,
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
    let router = McpSurface::new(fx.tokens, fx.app)
        .with_config(json_config())
        .into_router_for(ToolsetKind::Coordinator);
    let (status, _) = post_json(router, None, INIT_BODY).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn unknown_token_is_401() {
    let fx = fixture().await;
    let router = McpSurface::new(fx.tokens, fx.app)
        .with_config(json_config())
        .into_router_for(ToolsetKind::Coordinator);
    let (status, _) = post_json(router, Some("tok-eve"), INIT_BODY).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn coordinator_lists_tools_and_whoami() {
    let fx = fixture().await;
    let coord_id = fx.coord_id;
    let router = McpSurface::new(Arc::clone(&fx.tokens), fx.app)
        .with_config(json_config())
        .into_router_for(ToolsetKind::Coordinator);

    let (status, init) = post_json(router.clone(), Some("tok-coord"), INIT_BODY).await;
    assert_eq!(status, StatusCode::OK, "{init}");

    let list_body = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#;
    let (status, listed) = post_json(router.clone(), Some("tok-coord"), list_body).await;
    assert_eq!(status, StatusCode::OK, "{listed}");
    let names = tool_names(&listed);
    assert!(
        names.iter().any(|n| n == "spawn_agent"),
        "missing spawn_agent in {names:?}"
    );
    assert!(names.iter().any(|n| n == "list_agents"));
    assert!(names.iter().any(|n| n == "whoami"));

    let whoami_body = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"whoami","arguments":{}}}"#;
    let (status, whoami) = post_json(router, Some("tok-coord"), whoami_body).await;
    assert_eq!(status, StatusCode::OK, "{whoami}");
    let text = tool_text(&whoami);
    assert!(text.contains(&coord_id.to_string()), "whoami text={text}");
    assert!(text.contains("toolset=coordinator"), "whoami text={text}");
}

#[tokio::test]
async fn worker_tools_list_omits_spawn_agent() {
    let fx = fixture().await;
    let router = McpSurface::new(fx.tokens, fx.app)
        .with_config(json_config())
        .into_router_for(ToolsetKind::Worker);
    let list_body = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#;
    let (status, listed) = post_json(router, Some("tok-worker"), list_body).await;
    assert_eq!(status, StatusCode::OK, "{listed}");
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
    let router = McpSurface::new(fx.tokens, fx.app)
        .with_config(json_config())
        .into_router_for(ToolsetKind::Coordinator);
    let call = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"list_agents","arguments":{}}}"#;
    let (status, result) = post_json(router, Some("tok-coord"), call).await;
    assert_eq!(status, StatusCode::OK, "{result}");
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
        .map(|tools| {
            tools
                .iter()
                .filter_map(|tool| tool.get("name")?.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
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
