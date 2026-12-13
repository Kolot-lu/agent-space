//! WebSocket client smoke tests for `/ui`.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_app::testing::{FakeConnector, FakeWorkspace, memory_deps, write_bare_git_dir};
use kas_app::{BroadcastEventBus, EventBus, MailboxService, PermissionPrompt};
use kas_domain::{
    AgentEventKind, AgentId as DomainAgentId, MessageKind, PermissionOption, PermissionOptionKind,
    Recipient, Sender,
};
use kas_protocol::{
    AgentKind, AgentStatus, ClientMessage, Command, CommandOutput, ErrorCode, ModelChoice,
    NewAgent, Outcome, PROTOCOL_VERSION, PermissionMode, PermissionStatus, RequestId,
    ServerMessage,
};
use kas_server::UiServer;
use kas_server::testing::{
    connect, create_project_and_await_list, create_spawn_and_list_idle, expect_welcome,
    fake_doctor_runner, recv_server, send_client, send_request, test_agent_service,
};
use std::sync::Arc;
use tokio::net::TcpListener;

struct Harness {
    url: String,
    connector: Arc<FakeConnector>,
    mailbox: Arc<MailboxService>,
}

fn make_git_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(dir.path(), "main");
    dir
}

async fn serve(token: &str) -> Harness {
    let bus = Arc::new(BroadcastEventBus::new(64));
    let connector = Arc::new(FakeConnector::new());
    let workspace_root = std::env::temp_dir().join("kas-server-ws-client-wt");
    let deps = memory_deps(
        Arc::clone(&bus) as Arc<dyn EventBus>,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::new(FakeWorkspace::new(workspace_root)),
    );
    let (agents, mailbox, coordinator) = test_agent_service(deps.clone()).await;
    let app = UiServer::new(
        deps,
        agents,
        Arc::clone(&mailbox),
        coordinator,
        fake_doctor_runner(),
        token.to_owned(),
    )
    .router();
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve");
    });
    Harness {
        url: format!("ws://{addr}/ui"),
        connector,
        mailbox,
    }
}

fn hello(token: &str, protocol_version: u32) -> ClientMessage {
    ClientMessage::Hello {
        protocol_version,
        token: token.to_owned(),
        client: "kas-server-test".into(),
    }
}

fn sample_new_agent() -> NewAgent {
    NewAgent {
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
    }
}

fn allow_options() -> Vec<PermissionOption> {
    vec![
        PermissionOption {
            id: "allow".into(),
            label: "ok".into(),
            kind: PermissionOptionKind::AllowOnce,
        },
        PermissionOption {
            id: "reject".into(),
            label: "no".into(),
            kind: PermissionOptionKind::RejectOnce,
        },
    ]
}

async fn assert_rejected(ws: &mut kas_server::testing::WsStream, code: ErrorCode) {
    let ServerMessage::Rejected { error } = recv_server(ws).await else {
        panic!("expected Rejected frame");
    };
    assert_eq!(error.code, code);
}

async fn connect_welcomed(token: &str) -> (kas_server::testing::WsStream, Harness) {
    let harness = serve(token).await;
    let mut ws = connect(&harness.url).await;
    send_client(&mut ws, &hello(token, PROTOCOL_VERSION)).await;
    expect_welcome(&mut ws).await;
    (ws, harness)
}

async fn expect_success(ws: &mut kas_server::testing::WsStream, request_id: RequestId) -> Outcome {
    loop {
        match recv_server(ws).await {
            ServerMessage::Response { id, outcome } if id == request_id => return outcome,
            ServerMessage::Event { .. } => {}
            other => panic!("unexpected frame while waiting for {request_id:?}: {other:?}"),
        }
    }
}

fn parse_domain_agent_id(id: &kas_protocol::AgentId) -> DomainAgentId {
    id.as_str().parse().expect("agent id")
}

#[tokio::test]
async fn rejects_bad_token() {
    let harness = serve("secret").await;
    let mut ws = connect(&harness.url).await;
    send_client(&mut ws, &hello("wrong", PROTOCOL_VERSION)).await;
    assert_rejected(&mut ws, ErrorCode::Unauthorized).await;
}

#[tokio::test]
async fn rejects_bad_version() {
    let harness = serve("secret").await;
    let mut ws = connect(&harness.url).await;
    send_client(&mut ws, &hello("secret", PROTOCOL_VERSION + 1)).await;
    assert_rejected(&mut ws, ErrorCode::VersionMismatch).await;
}

#[tokio::test]
async fn hello_create_list_and_event_push() {
    let harness = serve("secret").await;
    let mut ws = connect(&harness.url).await;
    send_client(&mut ws, &hello("secret", PROTOCOL_VERSION)).await;
    match recv_server(&mut ws).await {
        ServerMessage::Welcome {
            protocol_version,
            daemon_version,
        } => {
            assert_eq!(protocol_version, PROTOCOL_VERSION);
            assert_ne!(daemon_version, "");
        }
        other => panic!("expected welcome, got {other:?}"),
    }

    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let result =
        create_project_and_await_list(&mut ws, "Demo", path, RequestId(1), RequestId(2), true)
            .await;
    assert!(
        result.listed,
        "ListProjects should contain the created project"
    );
    assert!(
        result.saw_project_saved,
        "expected ProjectSaved push after CreateProject"
    );
}

#[tokio::test]
async fn hello_create_project_spawn_agent_reaches_idle() {
    let (mut ws, _harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let agent = create_spawn_and_list_idle(&mut ws, path, sample_new_agent()).await;
    assert_eq!(agent.name, "worker");
    assert_eq!(agent.status, AgentStatus::Idle);
}

#[tokio::test]
async fn set_permission_mode_returns_agent_and_pushes_saved() {
    let (mut ws, _harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let agent = create_spawn_and_list_idle(&mut ws, path, sample_new_agent()).await;
    assert_eq!(agent.permission_mode, PermissionMode::Manual);
    let agent_id = agent.id.clone();
    send_request(
        &mut ws,
        RequestId(10),
        Command::SetPermissionMode {
            agent: agent_id.clone(),
            mode: PermissionMode::Auto,
        },
    )
    .await;
    let mut saw_saved = false;
    let mut updated = None;
    for _ in 0..20 {
        match recv_server(&mut ws).await {
            ServerMessage::Response {
                id,
                outcome:
                    Outcome::Success {
                        output: CommandOutput::Agent { agent: returned },
                    },
            } => {
                assert_eq!(id, RequestId(10));
                updated = Some(returned);
            }
            ServerMessage::Event {
                event: kas_protocol::Event::AgentSaved { agent: saved },
            } if saved.id == agent_id && saved.permission_mode == PermissionMode::Auto => {
                saw_saved = true;
            }
            ServerMessage::Event { .. } => {}
            other => panic!("unexpected frame: {other:?}"),
        }
        if updated.is_some() && saw_saved {
            break;
        }
    }
    let updated = updated.expect("SetPermissionMode response");
    assert_eq!(updated.permission_mode, PermissionMode::Auto);
    assert!(saw_saved, "expected AgentSaved event with Auto mode");
}

#[tokio::test]
async fn tail_events_returns_history_and_pages_by_after_seq() {
    let (mut ws, harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let agent = create_spawn_and_list_idle(&mut ws, path, sample_new_agent()).await;
    let domain_id = parse_domain_agent_id(&agent.id);
    let session = harness
        .connector
        .session(domain_id)
        .expect("live fake session");
    session.emit(AgentEventKind::Started).await;
    session
        .emit(AgentEventKind::AssistantText { text: "one".into() })
        .await;
    session
        .emit(AgentEventKind::AssistantText { text: "two".into() })
        .await;

    send_request(
        &mut ws,
        RequestId(20),
        Command::TailEvents {
            agent: agent.id.clone(),
            after_seq: 0,
            limit: 2,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::AgentEvents { events },
    } = expect_success(&mut ws, RequestId(20)).await
    else {
        panic!("expected AgentEvents");
    };
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].seq, 1);
    assert_eq!(events[1].seq, 2);
    assert!(events[0].seq < events[1].seq);

    send_request(
        &mut ws,
        RequestId(21),
        Command::TailEvents {
            agent: agent.id,
            after_seq: 2,
            limit: 10,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::AgentEvents { events },
    } = expect_success(&mut ws, RequestId(21)).await
    else {
        panic!("expected AgentEvents page");
    };
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].seq, 3);
}

#[tokio::test]
async fn list_messages_returns_unread_newest_first() {
    let (mut ws, harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let agent = create_spawn_and_list_idle(&mut ws, path, sample_new_agent()).await;
    let project_id = agent.project_id.clone();
    let domain_project = project_id.as_str().parse().expect("project id");
    let domain_agent = parse_domain_agent_id(&agent.id);

    harness
        .mailbox
        .send(
            domain_project,
            Sender::User,
            Recipient::Agent { id: domain_agent },
            MessageKind::Note,
            "hello".into(),
            "please read".into(),
            None,
        )
        .await
        .expect("send message");

    send_request(
        &mut ws,
        RequestId(30),
        Command::ListMessages {
            project: project_id,
            limit: 50,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Messages { messages },
    } = expect_success(&mut ws, RequestId(30)).await
    else {
        panic!("expected Messages");
    };
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].subject, "hello");
    assert_eq!(messages[0].body, "please read");
    assert!(messages[0].read_at.is_none());
}

#[tokio::test]
async fn list_pending_permissions_then_gone_after_answer() {
    let (mut ws, harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let agent = create_spawn_and_list_idle(&mut ws, path, sample_new_agent()).await;
    let project_id = agent.project_id.clone();
    let domain_agent = parse_domain_agent_id(&agent.id);
    send_request(
        &mut ws,
        RequestId(39),
        Command::SendInput {
            agent: agent.id.clone(),
            text: "need tool".into(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Done,
    } = expect_success(&mut ws, RequestId(39)).await
    else {
        panic!("expected SendInput Done");
    };
    let request_id = harness
        .connector
        .session(domain_agent)
        .expect("session")
        .request_permission(PermissionPrompt {
            tool_title: "Bash".into(),
            description: "run ls".into(),
            options: allow_options(),
        })
        .await;

    send_request(
        &mut ws,
        RequestId(40),
        Command::ListPendingPermissions {
            project: project_id.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Permissions { requests },
    } = expect_success(&mut ws, RequestId(40)).await
    else {
        panic!("expected Permissions");
    };
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].id.as_str(), request_id.to_string());
    assert!(matches!(requests[0].status, PermissionStatus::Pending));

    send_request(
        &mut ws,
        RequestId(41),
        Command::AnswerPermission {
            request: requests[0].id.clone(),
            option_id: "allow".into(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Done,
    } = expect_success(&mut ws, RequestId(41)).await
    else {
        panic!("expected Done");
    };

    send_request(
        &mut ws,
        RequestId(42),
        Command::ListPendingPermissions {
            project: project_id,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Permissions { requests },
    } = expect_success(&mut ws, RequestId(42)).await
    else {
        panic!("expected empty Permissions");
    };
    assert_eq!(requests.len(), 0);
}

#[tokio::test]
async fn doctor_returns_fake_provider_report() {
    let (mut ws, _harness) = connect_welcomed("secret").await;
    send_request(&mut ws, RequestId(50), Command::Doctor).await;
    let Outcome::Success {
        output: CommandOutput::Doctor { report },
    } = expect_success(&mut ws, RequestId(50)).await
    else {
        panic!("expected Doctor");
    };
    assert!(
        report
            .providers
            .iter()
            .any(|p| p.provider == "fake" && p.installed),
        "expected fake provider present: {report:?}"
    );
    assert!(
        report.tools.iter().any(|t| t.name == "git" && t.installed),
        "expected git tool: {report:?}"
    );
}
