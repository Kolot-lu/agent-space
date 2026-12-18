//! Shared HTTP fixture helpers for kas-mcp integration tests.

#![allow(clippy::expect_used, clippy::unwrap_used, dead_code)]

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use kas_app::ports::{CommandRunner, ProgressParsers, SystemLoad, SystemMonitor};
use kas_app::testing::utc_limit_service;
use kas_app::testing::{
    FakeArtifactFetcher, FakeCommandRunner, FakeConnector, FakeInstallPlanner,
    FakeModelCatalogRepo, FakeModelDiscovery, FakeProgressParsers, FakeSettingsRepo,
    FakeSystemMonitor, FakeWorkspace, FixedClock, InMemorySecretStore, RecordingDeliverer,
    RecordingEventBus, ScriptedProviderSetup, memory_deps, sample_model, write_bare_git_dir,
};
use kas_app::{
    AgentService, CommandDeps, CommandLimits, CommandService, EventBus, LimitService,
    MailboxService, MessageDeliverer, ModelCatalogRepo, ModelCatalogService, ModelOption,
    ProjectService, ProviderInstallPorts, ProviderSetupService, SecretStore, SettingsRepo,
    SettingsService,
};
use kas_domain::{
    AgentId, AgentKind, AgentName, ModelChoice, ModelDefaults, ModelId, PermissionMode,
    ProjectName, ProviderId, RoleName,
};
use kas_mcp::{McpApp, McpCaller, McpSurface, TokenRegistry, ToolsetKind};
use rmcp::transport::StreamableHttpServerConfig;
use serde_json::Value;
use std::sync::Arc;
use time::{Duration, OffsetDateTime, UtcOffset};
use tower::ServiceExt;

pub(crate) const INIT_BODY: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#;
pub(crate) const LIST_BODY: &str = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#;

pub(crate) struct Fixture {
    pub tokens: Arc<TokenRegistry>,
    pub app: McpApp,
    pub agents: Arc<AgentService>,
    pub limits: Arc<LimitService>,
    pub commands: Arc<CommandService>,
    pub command_runner: Arc<FakeCommandRunner>,
    pub settings: Arc<SettingsService>,
    pub bus: Arc<RecordingEventBus>,
    pub project_id: kas_domain::ProjectId,
    pub coord_id: AgentId,
    pub worker_id: AgentId,
    pub _git: tempfile::TempDir,
}

pub(crate) fn settings_model(provider: &str, model: &str) -> ModelChoice {
    ModelChoice {
        provider: ProviderId::new(provider).unwrap(),
        model: ModelId::new(model).unwrap(),
        reasoning_effort: None,
    }
}

pub(crate) fn register_catalog(connector: &FakeConnector, provider: &str, models: &[&str]) {
    let id = ProviderId::new(provider).unwrap();
    connector.register_provider(id.clone(), true);
    connector.set_models(
        id,
        models
            .iter()
            .map(|model| ModelOption {
                id: ModelId::new(*model).unwrap(),
                display_name: None,
                reasoning_efforts: Vec::new(),
            })
            .collect(),
    );
}

pub(crate) fn model_catalog(
    connector: &Arc<FakeConnector>,
    bus: &Arc<RecordingEventBus>,
    providers_root: &str,
) -> Arc<ModelCatalogService> {
    let settings_repo = Arc::new(FakeSettingsRepo::new());
    let setup = Arc::new(ProviderSetupService::new(
        Arc::clone(connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::new(ScriptedProviderSetup::new()) as Arc<dyn kas_app::ProviderSetup>,
        Arc::new(InMemorySecretStore::new()) as Arc<dyn SecretStore>,
        Arc::clone(&settings_repo) as Arc<dyn SettingsRepo>,
        Arc::clone(bus) as Arc<dyn EventBus>,
        ProviderInstallPorts {
            planner: Arc::new(FakeInstallPlanner::new()),
            fetcher: Arc::new(FakeArtifactFetcher::new()),
            providers_root: std::env::temp_dir().join(providers_root),
        },
    ));
    Arc::new(ModelCatalogService::new(
        Arc::clone(connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::new(FakeModelCatalogRepo::new()) as Arc<dyn ModelCatalogRepo>,
        Arc::new(FakeModelDiscovery::new()) as Arc<dyn kas_app::ModelDiscovery>,
        setup,
        Arc::new(FixedClock::new(
            OffsetDateTime::UNIX_EPOCH + Duration::hours(1),
        )) as Arc<dyn kas_app::Clock>,
        Arc::clone(bus) as Arc<dyn EventBus>,
    ))
}

fn insert_token(
    tokens: &TokenRegistry,
    token: &str,
    agent_id: AgentId,
    project_id: kas_domain::ProjectId,
    toolset: ToolsetKind,
) {
    tokens
        .insert(
            token,
            McpCaller {
                agent_id,
                project_id,
                toolset,
            },
        )
        .unwrap();
}

#[allow(clippy::too_many_lines)]
pub(crate) async fn fixture(workspace_leaf: &str) -> Fixture {
    let bus = Arc::new(RecordingEventBus::new());
    let connector = Arc::new(FakeConnector::new());
    register_catalog(&connector, "claude", &["opus"]);
    register_catalog(&connector, "fake", &["resolved-worker", "role-model"]);
    let workspace = Arc::new(FakeWorkspace::new(
        std::env::temp_dir().join(workspace_leaf),
    ));
    let deps = memory_deps(
        Arc::clone(&bus) as Arc<dyn EventBus>,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        workspace as Arc<dyn kas_app::Workspace>,
    );
    let mailbox = Arc::new(MailboxService::new(
        deps.clone(),
        Arc::new(RecordingDeliverer::new()) as Arc<dyn MessageDeliverer>,
    ));
    let agents = Arc::new(AgentService::new(deps.clone(), Arc::clone(&mailbox)));
    let git = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(git.path(), "main");
    let project = ProjectService::new(deps.clone())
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
    insert_token(
        &tokens,
        "tok-coord",
        coord.id(),
        project.id(),
        ToolsetKind::Coordinator,
    );
    insert_token(
        &tokens,
        "tok-worker",
        worker.id(),
        project.id(),
        ToolsetKind::Worker,
    );
    insert_token(
        &tokens,
        "tok",
        coord.id(),
        project.id(),
        ToolsetKind::Coordinator,
    );
    let settings = Arc::new(
        SettingsService::load(
            Arc::new(FakeSettingsRepo::new()),
            Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
            Arc::clone(&bus) as Arc<dyn EventBus>,
            ModelDefaults {
                coordinator: settings_model("claude", "opus"),
                worker: settings_model("fake", "resolved-worker"),
            },
        )
        .await
        .expect("load settings"),
    );
    let catalog = model_catalog(&connector, &bus, "kas-mcp-test-providers");
    let (commands, command_runner) = mcp_command_service(&deps, &agents, &bus);
    let checkpoints =
        kas_app::CheckpointService::new(deps.clone(), Arc::clone(&agents), Arc::clone(&mailbox));
    let review = kas_app::ReviewService::new(deps.clone(), Arc::clone(&mailbox))
        .with_checkpoints(Arc::clone(&checkpoints));
    let limits = utc_limit_service(deps.clone(), Arc::clone(&agents), Arc::clone(&mailbox));
    let app = McpApp::new(
        deps,
        Arc::clone(&agents),
        mailbox,
        Arc::clone(&commands),
        Arc::clone(&settings),
        catalog,
        review,
        checkpoints,
        Arc::clone(&limits),
        UtcOffset::UTC,
    );
    Fixture {
        tokens,
        app,
        agents,
        limits,
        commands,
        command_runner,
        settings,
        bus,
        project_id: project.id(),
        coord_id: coord.id(),
        worker_id: worker.id(),
        _git: git,
    }
}

fn mcp_command_service(
    deps: &kas_app::Deps,
    agents: &Arc<AgentService>,
    bus: &Arc<RecordingEventBus>,
) -> (Arc<CommandService>, Arc<FakeCommandRunner>) {
    let runner = Arc::new(FakeCommandRunner::new());
    let monitor = Arc::new(FakeSystemMonitor::new());
    monitor.set_load(SystemLoad {
        ram_used_percent: 42,
        ram_total_bytes: 32 << 30,
        ram_available_bytes: 18 << 30,
        swap_used_percent: 1,
        cpu_percent: 18,
        sampled_at: OffsetDateTime::UNIX_EPOCH + Duration::minutes(3),
    });
    let limits = CommandLimits::default();
    let parsers = Arc::new(FakeProgressParsers::new()) as Arc<dyn ProgressParsers>;
    let deliverer = Arc::clone(agents) as Arc<dyn MessageDeliverer>;
    let service = CommandService::new(
        CommandDeps {
            clock: Arc::clone(&deps.clock),
            ids: Arc::clone(&deps.ids),
            bus: Arc::clone(bus) as Arc<dyn EventBus>,
            agents: Arc::clone(&deps.agents),
            projects: Arc::clone(&deps.projects),
            deliverer,
            runner: Arc::clone(&runner) as Arc<dyn CommandRunner>,
            monitor: monitor as Arc<dyn SystemMonitor>,
            parsers,
            settings: Arc::new(FakeSettingsRepo::new()) as Arc<dyn SettingsRepo>,
        },
        limits,
    );
    (service, runner)
}

pub(crate) fn json_config() -> StreamableHttpServerConfig {
    StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_sse_keep_alive(None)
}

pub(crate) fn router_for(fx: &Fixture, kind: ToolsetKind) -> axum::Router {
    McpSurface::new(Arc::clone(&fx.tokens), fx.app.clone())
        .with_config(json_config())
        .into_router_for(kind)
}

pub(crate) fn combined_router(fx: &Fixture) -> axum::Router {
    McpSurface::new(Arc::clone(&fx.tokens), fx.app.clone())
        .with_config(json_config())
        .into_router()
}

pub(crate) async fn post_ok(router: axum::Router, token: &str, body: &str) -> Value {
    let (status, value) = post_json(router, Some(token), body).await;
    assert_eq!(status, StatusCode::OK, "{value}");
    value
}

pub(crate) async fn post_json(
    router: axum::Router,
    token: Option<&str>,
    body: &str,
) -> (StatusCode, Value) {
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

pub(crate) fn tool_names(response: &Value) -> Vec<String> {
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

pub(crate) fn tool_text(response: &Value) -> String {
    response
        .pointer("/result/content")
        .and_then(|content| content.as_array())
        .into_iter()
        .flatten()
        .filter_map(|block| block.get("text")?.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Calls a coordinator tool and returns concatenated text content.
pub(crate) async fn call_coord_tool(fx: &Fixture, name: &str, args: &str) -> String {
    let router = router_for(fx, ToolsetKind::Coordinator);
    let body = format!(
        r#"{{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{{"name":"{name}","arguments":{args}}}}}"#
    );
    tool_text(&post_ok(router, "tok-coord", &body).await)
}

/// Finds a tool's `inputSchema` (and top-level description) from a tools/list response.
pub(crate) fn tool_schema<'a>(listed: &'a Value, name: &str) -> Option<&'a Value> {
    tools_array(listed)
        .iter()
        .find(|tool| tool.get("name").and_then(Value::as_str) == Some(name))
}

pub(crate) fn tools_array(response: &Value) -> &[Value] {
    response
        .pointer("/result/tools")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}
