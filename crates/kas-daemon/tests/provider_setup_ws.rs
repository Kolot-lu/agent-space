//! Provider setup commands over `/ui`, with the launch key recorded on a fake connector.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::too_many_lines
)]

use kas_app::testing::{
    FakeArtifactFetcher, FakeConnector, FakeInstallPlanner, FakeProviderAuth, FakeSettingsRepo,
    FakeSignInScript, FakeWorkspace, InMemorySecretStore, RecordingUrlOpener,
    ScriptedProviderSetup, memory_deps, write_bare_git_dir,
};
use kas_app::{
    BroadcastEventBus, EventBus, InstallPlanner, ProviderAuthPorts, ProviderInstallPorts,
    ProviderSetupService, SecretStore, SettingsRepo,
};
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
use std::path::{Path, PathBuf};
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
    let ws = bind_ui(
        root.path(),
        Arc::clone(&connector),
        secrets,
        settings,
        Arc::new(FakeInstallPlanner::new()) as Arc<dyn InstallPlanner>,
    )
    .await;
    (ws, connector)
}

struct UiBind {
    root: PathBuf,
    connector: Arc<FakeConnector>,
    secrets: Arc<InMemorySecretStore>,
    settings: Arc<FakeSettingsRepo>,
    planner: Arc<dyn InstallPlanner>,
    scripted: Arc<ScriptedProviderSetup>,
    auth: Arc<FakeProviderAuth>,
    opener: Arc<RecordingUrlOpener>,
}

async fn bind_ui(
    root: &Path,
    connector: Arc<FakeConnector>,
    secrets: Arc<InMemorySecretStore>,
    settings: Arc<FakeSettingsRepo>,
    planner: Arc<dyn InstallPlanner>,
) -> WsStream {
    bind_ui_parts(UiBind {
        root: root.to_path_buf(),
        connector,
        secrets,
        settings,
        planner,
        scripted: Arc::new(ScriptedProviderSetup::new()),
        auth: Arc::new(FakeProviderAuth::new()),
        opener: Arc::new(RecordingUrlOpener::new()),
    })
    .await
}

async fn bind_ui_parts(parts: UiBind) -> WsStream {
    let UiBind {
        root,
        connector,
        secrets,
        settings,
        planner,
        scripted,
        auth,
        opener,
    } = parts;
    let bus = Arc::new(BroadcastEventBus::new(64));
    let mut deps = memory_deps(
        Arc::clone(&bus) as Arc<dyn EventBus>,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::new(FakeWorkspace::new(root.join("worktrees"))),
    );
    deps.launch = Arc::new(ProviderLaunchPrep::new(
        Arc::clone(&settings) as Arc<dyn SettingsRepo>,
        Arc::clone(&secrets) as Arc<dyn SecretStore>,
        SearchRoots::new(root.join("empty-home"), Vec::new()),
    ));
    let setup = Arc::new(
        ProviderSetupService::new(
            Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
            Arc::clone(&scripted) as Arc<dyn kas_app::ProviderSetup>,
            Arc::clone(&secrets) as Arc<dyn SecretStore>,
            Arc::clone(&settings) as Arc<dyn SettingsRepo>,
            Arc::clone(&deps.bus),
            ProviderInstallPorts {
                planner,
                fetcher: Arc::new(FakeArtifactFetcher::new()) as Arc<dyn kas_app::ArtifactFetcher>,
                providers_root: root.join("providers"),
            },
        )
        .with_auth(ProviderAuthPorts::new(
            Arc::clone(&auth) as Arc<dyn kas_app::ProviderAuth>,
            Arc::clone(&opener) as Arc<dyn kas_app::UrlOpener>,
        ))
        .with_sign_in_timing(Duration::from_millis(20), Duration::from_secs(2)),
    );
    let (agents, mailbox, coordinator, settings_service) =
        kas_server::testing::test_agent_service(deps.clone()).await;
    let commands = kas_server::testing::test_command_service(&deps, &mailbox).service;
    let panic = kas_app::PanicService::new(Arc::clone(&agents), Arc::clone(&commands));
    let checkpoints =
        kas_app::CheckpointService::new(deps.clone(), Arc::clone(&agents), Arc::clone(&mailbox));
    let review = kas_app::ReviewService::new(deps.clone(), Arc::clone(&mailbox))
        .with_checkpoints(Arc::clone(&checkpoints));
    let model_catalog = Arc::new(kas_app::ModelCatalogService::new(
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::new(kas_app::testing::FakeModelCatalogRepo::new()),
        Arc::new(kas_app::testing::FakeModelDiscovery::new()),
        Arc::clone(&setup),
        Arc::clone(&deps.clock),
        Arc::clone(&deps.bus),
    ));
    let data = kas_app::DataService::new(
        Arc::new(kas_app::testing::FakeBackupStore::new(root.clone())),
        Arc::clone(&settings) as Arc<dyn SettingsRepo>,
        Arc::clone(&deps.projects),
        Arc::clone(&deps.agents),
        9,
    );
    let limits = kas_app::testing::utc_limit_service(
        deps.clone(),
        Arc::clone(&agents),
        Arc::clone(&mailbox),
    );
    let host = UiHost {
        commands,
        panic,
        review,
        checkpoints,
        data,
        limits,
        setup,
        model_catalog,
        doctor: kas_server::testing::fake_doctor_runner(),
        identity: kas_server::DaemonIdentity::for_tests(),
        shutdown: kas_server::ShutdownHandle::new(),
    };
    let app = UiServer::new(
        deps,
        agents,
        mailbox,
        coordinator,
        settings_service,
        host,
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
    ws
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

#[tokio::test]
async fn provider_install_emits_progress_then_state_changed() {
    let root = tempfile::tempdir().expect("temp");
    let connector = Arc::new(FakeConnector::new());
    connector.register_provider(ProviderId::new("claude").expect("id"), true);
    let planner = Arc::new(FakeInstallPlanner::new());
    planner.set_plan(kas_app::testing::sample_plan(
        ProviderId::new("claude").expect("id"),
        "1.0.0",
        "claude",
    ));
    let mut ws = bind_ui(
        root.path(),
        connector,
        Arc::new(InMemorySecretStore::new()),
        Arc::new(FakeSettingsRepo::new()),
        Arc::clone(&planner) as Arc<dyn InstallPlanner>,
    )
    .await;
    send_request(
        &mut ws,
        RequestId(1),
        Command::ProviderInstall {
            provider: "claude".into(),
        },
    )
    .await;
    expect_install_progress_and_ready(&mut ws).await;
}

async fn expect_install_progress_and_ready(ws: &mut WsStream) {
    let mut saw_progress = false;
    let mut saw_ready_state = false;
    let mut saw_response = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    while tokio::time::Instant::now() < deadline
        && !(saw_progress && saw_ready_state && saw_response)
    {
        let Some(message) =
            kas_server::testing::recv_server_timeout(ws, Duration::from_millis(500)).await
        else {
            break;
        };
        match message {
            ServerMessage::Event {
                event: Event::ProviderInstallProgress { .. },
            } => saw_progress = true,
            ServerMessage::Event {
                event: Event::ProviderStateChanged { status },
            } if status.state != kas_protocol::ProviderSetupState::Installing => {
                saw_ready_state = true;
            }
            ServerMessage::Response { id, outcome } => {
                assert_eq!(id, RequestId(1));
                assert!(matches!(
                    outcome,
                    Outcome::Success {
                        output: CommandOutput::ProviderStatus { .. }
                    }
                ));
                saw_response = true;
            }
            ServerMessage::Event {
                event: Event::ProviderStateChanged { .. },
            } => {}
            other => panic!("unexpected frame {other:?}"),
        }
    }
    assert!(saw_progress, "expected provider_install_progress");
    assert!(
        saw_ready_state,
        "expected provider_state_changed after install"
    );
    assert!(saw_response, "expected install response");
}

#[tokio::test]
async fn provider_sign_in_emits_signing_in_without_cli_output() {
    let root = tempfile::tempdir().expect("temp");
    let connector = Arc::new(FakeConnector::new());
    connector.register_provider(ProviderId::new("claude").expect("id"), true);
    let settings = Arc::new(FakeSettingsRepo::new());
    let scripted = Arc::new(ScriptedProviderSetup::new());
    let path = root.path().join("claude-bin");
    std::fs::write(&path, b"fake").expect("bin");
    scripted.set_found(vec![(path.clone(), kas_app::BinarySource::UserInstall)]);
    settings
        .save_provider_binary(&ProviderId::new("claude").expect("id"), &path)
        .await
        .expect("save");
    let auth = Arc::new(FakeProviderAuth::new());
    auth.set_start(FakeSignInScript::Url(
        "https://claude.ai/oauth/authorize?code=PLACEHOLDER".into(),
    ));
    let opener = Arc::new(RecordingUrlOpener::new());
    let mut ws = bind_ui_parts(UiBind {
        root: root.path().to_path_buf(),
        connector,
        secrets: Arc::new(InMemorySecretStore::new()),
        settings,
        planner: Arc::new(FakeInstallPlanner::new()) as Arc<dyn InstallPlanner>,
        scripted,
        auth,
        opener,
    })
    .await;
    send_request(
        &mut ws,
        RequestId(1),
        Command::ProviderSignIn {
            provider: "claude".into(),
        },
    )
    .await;
    let mut saw_signing_in = false;
    let mut saw_response = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    while tokio::time::Instant::now() < deadline && !(saw_signing_in && saw_response) {
        let Some(message) =
            kas_server::testing::recv_server_timeout(&mut ws, Duration::from_millis(500)).await
        else {
            break;
        };
        match message {
            ServerMessage::Event {
                event: Event::ProviderStateChanged { status },
            } => {
                assert_eq!(status.state, kas_protocol::ProviderSetupState::SigningIn);
                assert!(status.sign_in.is_some());
                let debug = format!("{status:?}");
                assert!(
                    !debug.contains("PLACEHOLDER-SECRET") && !debug.contains("auth login output"),
                    "must not leak CLI output: {debug}"
                );
                saw_signing_in = true;
            }
            ServerMessage::Response { id, outcome } => {
                assert_eq!(id, RequestId(1));
                match outcome {
                    Outcome::Success {
                        output: CommandOutput::ProviderStatus { status },
                    } => {
                        assert_eq!(status.state, kas_protocol::ProviderSetupState::SigningIn);
                        assert!(status.sign_in.as_ref().is_some_and(|s| {
                            s.login_url.as_deref()
                                == Some("https://claude.ai/oauth/authorize?code=PLACEHOLDER")
                        }));
                        saw_response = true;
                    }
                    other => panic!("expected status, got {other:?}"),
                }
            }
            other => panic!("unexpected frame {other:?}"),
        }
    }
    assert!(saw_signing_in, "expected provider_state_changed signing_in");
    assert!(saw_response, "expected sign-in response");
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
            description: None,
            icon: None,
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
