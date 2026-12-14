//! Provider setup commands over `/ui`, with the launch key recorded on a fake connector.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_app::testing::{
    FakeConnector, FakeSettingsRepo, FakeWorkspace, InMemorySecretStore, ScriptedProviderSetup,
    memory_deps, write_bare_git_dir,
};
use kas_app::{BroadcastEventBus, EventBus, ProviderSetupService, SecretStore, SettingsRepo};
use kas_domain::ProviderId;
use kas_protocol::{
    AgentKind, ClientMessage, Command, CommandOutput, Event, ModelChoice, NewAgent, Outcome,
    PROTOCOL_VERSION, PermissionMode, RequestId, SensitiveString, ServerMessage,
};
use kas_providers::{ProviderLaunchPrep, SearchRoots};
use kas_server::testing::{
    WsStream, connect, expect_agent_response, expect_project_response, expect_welcome, send_client,
    send_request,
};
use kas_server::{UiHost, UiServer};
use std::sync::Arc;
use std::time::Duration;

const API_KEY: &str = "placeholder-api-key";

#[tokio::test]
async fn statuses_omit_planned_and_the_key_reaches_launch() {
    let (mut ws, connector) = start_server().await;
    assert_available_providers(&mut ws).await;
    assert_key_is_not_on_the_wire(&mut ws).await;
    spawn_claude(&mut ws).await;
    let spec = connector.launches().into_iter().next().expect("launch");
    assert_eq!(spec.extra_env.get("ANTHROPIC_API_KEY"), Some(API_KEY));
}

async fn start_server() -> (WsStream, Arc<FakeConnector>) {
    let root = tempfile::tempdir().expect("temp");
    let connector = Arc::new(FakeConnector::new());
    connector.register_provider(ProviderId::new("claude").expect("id"), true);
    connector.register_provider(ProviderId::new("cursor").expect("id"), true);
    connector
        .register_planned("codex", "Codex")
        .expect("planned");
    let secrets = Arc::new(InMemorySecretStore::new());
    let settings = Arc::new(FakeSettingsRepo::new());
    let bus = Arc::new(BroadcastEventBus::new(64));
    let mut deps = memory_deps(
        Arc::clone(&bus) as Arc<dyn EventBus>,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::new(FakeWorkspace::new(root.path().join("worktrees"))),
    );
    deps.launch = Arc::new(ProviderLaunchPrep::new(
        Arc::clone(&settings) as Arc<dyn SettingsRepo>,
        Arc::clone(&secrets) as Arc<dyn SecretStore>,
        SearchRoots::new(root.path().join("empty-home"), Vec::new()),
    ));
    let setup = Arc::new(ProviderSetupService::new(
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::new(ScriptedProviderSetup::new()),
        Arc::clone(&secrets) as Arc<dyn SecretStore>,
        Arc::clone(&settings) as Arc<dyn SettingsRepo>,
        Arc::clone(&deps.bus),
    ));
    let (agents, mailbox, coordinator, settings_service) =
        kas_server::testing::test_agent_service(deps.clone()).await;
    let app = UiServer::new(
        deps,
        agents,
        mailbox,
        coordinator,
        settings_service,
        UiHost {
            setup,
            doctor: kas_server::testing::fake_doctor_runner(),
        },
        "test-token".into(),
    )
    .router();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve");
    });
    let mut ws = connect(&format!("ws://{addr}/ui")).await;
    send_client(
        &mut ws,
        &ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            token: "test-token".into(),
            client: "kas-daemon-test".into(),
        },
    )
    .await;
    expect_welcome(&mut ws).await;
    (ws, connector)
}

async fn assert_available_providers(ws: &mut WsStream) {
    send_request(ws, RequestId(1), Command::ProviderStatuses).await;
    let statuses = match kas_server::testing::expect_success(ws, RequestId(1)).await {
        Outcome::Success {
            output: CommandOutput::ProviderStatuses { statuses },
        } => statuses,
        other => panic!("expected statuses, got {other:?}"),
    };
    let ids: Vec<_> = statuses
        .iter()
        .map(|status| status.provider.as_str())
        .collect();
    assert_eq!(ids, ["claude", "cursor"]);
}

async fn assert_key_is_not_on_the_wire(ws: &mut WsStream) {
    send_request(
        ws,
        RequestId(2),
        Command::ProviderSetApiKey {
            provider: "claude".into(),
            key: SensitiveString::new(API_KEY),
        },
    )
    .await;
    let mut saw_event = false;
    let mut saw_response = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    while tokio::time::Instant::now() < deadline && !(saw_event && saw_response) {
        let Some(message) =
            kas_server::testing::recv_server_timeout(ws, Duration::from_millis(500)).await
        else {
            break;
        };
        let rendered = serde_json::to_string(&message).expect("json");
        assert!(
            !rendered.contains(API_KEY),
            "wire frame must not contain the API key"
        );
        match message {
            ServerMessage::Event {
                event: Event::ProviderStateChanged { .. },
            } => saw_event = true,
            ServerMessage::Response { id, outcome } => {
                assert_eq!(id, RequestId(2));
                assert!(matches!(
                    outcome,
                    Outcome::Success {
                        output: CommandOutput::ProviderStatus { .. }
                    }
                ));
                saw_response = true;
            }
            other => panic!("unexpected frame {other:?}"),
        }
    }
    assert!(saw_event, "provider_state_changed was not delivered");
    assert!(saw_response, "set api key response was not delivered");
}

async fn spawn_claude(ws: &mut WsStream) {
    let git = tempfile::tempdir().expect("git");
    write_bare_git_dir(git.path(), "main");
    send_request(
        ws,
        RequestId(3),
        Command::CreateProject {
            name: "Demo".into(),
            path: git.path().to_string_lossy().into_owned(),
        },
    )
    .await;
    let project = expect_project_response(ws, RequestId(3)).await;
    send_request(
        ws,
        RequestId(4),
        Command::SpawnAgent {
            project,
            agent: NewAgent {
                name: "worker".into(),
                role: "core".into(),
                kind: AgentKind::Worker,
                model: ModelChoice {
                    provider: "claude".into(),
                    model: "opus".into(),
                    reasoning_effort: None,
                },
                permission_mode: PermissionMode::Manual,
                task: None,
            },
        },
    )
    .await;
    expect_agent_response(ws, RequestId(4)).await;
}
