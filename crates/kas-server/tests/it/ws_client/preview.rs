//! `/ui` Preview commands: list, watch and the change event.

use super::*;
use kas_app::{AgentRoot, ListeningSocket};
use kas_domain::{
    Agent, AgentId, AgentKind, AgentName, BindScope, PermissionMode, ProjectId as DomainProject,
    RoleName,
};
use kas_protocol::{AgentId as WireAgent, BindScopeDto, ServerKindDto, ServerStateDto};

async fn seed_agent(harness: &UiHarness) -> AgentId {
    let id = AgentId::from_uuid(harness.deps.ids.next_uuid());
    let agent = Agent::new(
        id,
        DomainProject::from_uuid(uuid::Uuid::from_u128(1)),
        AgentName::new("ann").expect("name"),
        RoleName::new("core").expect("role"),
        AgentKind::Worker,
        kas_app::testing::sample_model(),
        PermissionMode::Manual,
    );
    harness.deps.agents.save(&agent).await.expect("save");
    id
}

fn serve_one(harness: &UiHarness, agent: AgentId, port: u16) {
    harness.preview_fakes.roots.set(vec![AgentRoot {
        agent,
        pids: vec![100],
        dirs: Vec::new(),
    }]);
    harness
        .preview_fakes
        .procs
        .set(200, 100, None, &["node", "vite"]);
    harness.preview_fakes.listening.set(vec![ListeningSocket {
        pid: 200,
        port,
        bind: BindScope::Loopback,
    }]);
}

#[tokio::test]
async fn list_preview_servers_round_trip() {
    let (mut ws, harness) = connect_welcomed("tok").await;
    let agent = seed_agent(&harness).await;
    serve_one(&harness, agent, 5173);
    let wire = WireAgent::new(agent.to_string());
    send_request(
        &mut ws,
        RequestId(1),
        Command::ListPreviewServers {
            agent: wire.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::PreviewServers { servers },
    } = expect_success(&mut ws, RequestId(1)).await
    else {
        panic!("expected preview servers");
    };
    assert_eq!(servers.len(), 1);
    assert_eq!(servers[0].agent, wire);
    assert_eq!(servers[0].port, 5173);
    assert_eq!(servers[0].bind, BindScopeDto::Loopback);
    assert_eq!(servers[0].kind, ServerKindDto::Frontend);
    assert_eq!(servers[0].state, ServerStateDto::Up);
    assert_eq!(servers[0].command, "node vite");
}

#[tokio::test]
async fn unknown_agent_is_a_failure() {
    let (mut ws, _harness) = connect_welcomed("tok").await;
    let missing = WireAgent::new(AgentId::from_uuid(uuid::Uuid::from_u128(77)).to_string());
    send_request(
        &mut ws,
        RequestId(1),
        Command::ListPreviewServers { agent: missing },
    )
    .await;
    assert!(matches!(
        expect_success(&mut ws, RequestId(1)).await,
        Outcome::Failure { .. }
    ));
}

#[tokio::test]
async fn a_change_reaches_the_client_as_an_event() {
    let (mut ws, harness) = connect_welcomed("tok").await;
    let agent = seed_agent(&harness).await;
    let wire = WireAgent::new(agent.to_string());
    send_request(
        &mut ws,
        RequestId(1),
        Command::WatchPreview {
            agent: wire.clone(),
            on: true,
        },
    )
    .await;
    assert!(matches!(
        expect_success(&mut ws, RequestId(1)).await,
        Outcome::Success {
            output: CommandOutput::Done
        }
    ));
    serve_one(&harness, agent, 3000);
    harness.preview.scan().await.expect("scan");
    loop {
        match recv_server(&mut ws).await {
            kas_protocol::ServerMessage::Event {
                event: Event::PreviewServersChanged { agent, servers },
            } => {
                assert_eq!(agent, wire);
                assert_eq!(servers.len(), 1);
                assert_eq!(servers[0].port, 3000);
                return;
            }
            kas_protocol::ServerMessage::Event { .. } => {}
            other => panic!("expected PreviewServersChanged, got {other:?}"),
        }
    }
}

#[tokio::test]
async fn closing_the_connection_drops_its_watch() {
    let (mut ws, harness) = connect_welcomed("tok").await;
    let agent = seed_agent(&harness).await;
    send_request(
        &mut ws,
        RequestId(1),
        Command::WatchPreview {
            agent: WireAgent::new(agent.to_string()),
            on: true,
        },
    )
    .await;
    expect_success(&mut ws, RequestId(1)).await;
    assert_eq!(harness.preview.interval(), kas_app::WATCHED_INTERVAL);
    drop(ws);
    for _ in 0..200 {
        if harness.preview.interval() == kas_app::IDLE_INTERVAL {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("watch outlived the connection");
}

fn capture(agent: &WireAgent, port: u16, path: Option<&str>, width: Option<u32>) -> Command {
    Command::CapturePreviewScreenshot {
        agent: agent.clone(),
        port,
        path: path.map(str::to_owned),
        width,
        height: None,
        wait_ms: None,
    }
}

async fn settings(
    ws: &mut kas_server::testing::WsStream,
    id: u32,
    command: Command,
) -> Option<String> {
    send_request(ws, RequestId(id), command).await;
    let Outcome::Success {
        output: CommandOutput::PreviewSettings { browser_path },
    } = expect_success(ws, RequestId(id)).await
    else {
        panic!("expected settings");
    };
    browser_path
}

#[tokio::test]
async fn screenshots_round_trip() {
    let (mut ws, harness) = connect_welcomed("tok").await;
    let agent = seed_agent(&harness).await;
    serve_one(&harness, agent, 5173);
    let wire = WireAgent::new(agent.to_string());
    send_request(
        &mut ws,
        RequestId(1),
        capture(&wire, 5173, Some("/docs"), Some(800)),
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Attachment { attachment },
    } = expect_success(&mut ws, RequestId(1)).await
    else {
        panic!("expected an attachment");
    };
    assert!(attachment.name.starts_with("preview-5173-"));
    assert_eq!(
        harness.preview_fakes.taker.captures(),
        vec![("http://127.0.0.1:5173/docs".to_owned(), (800, 900), 1500)]
    );
    let list = Command::ListPreviewScreenshots {
        agent: wire.clone(),
        limit: 5,
    };
    send_request(&mut ws, RequestId(2), list).await;
    let Outcome::Success {
        output: CommandOutput::Attachments { attachments },
    } = expect_success(&mut ws, RequestId(2)).await
    else {
        panic!("expected attachments");
    };
    assert_eq!(attachments[0].id, attachment.id);
    send_request(&mut ws, RequestId(3), capture(&wire, 4000, None, None)).await;
    assert!(matches!(
        expect_success(&mut ws, RequestId(3)).await,
        Outcome::Failure { .. }
    ));
}

#[tokio::test]
async fn preview_settings_round_trip() {
    let (mut ws, _harness) = connect_welcomed("tok").await;
    assert_eq!(
        settings(&mut ws, 1, Command::GetPreviewSettings).await,
        None
    );
    let set = Command::SetPreviewSettings {
        browser_path: Some("/opt/chrome".into()),
    };
    assert_eq!(
        settings(&mut ws, 2, set).await.as_deref(),
        Some("/opt/chrome")
    );
    let got = settings(&mut ws, 3, Command::GetPreviewSettings).await;
    assert_eq!(got.as_deref(), Some("/opt/chrome"));
    let clear = Command::SetPreviewSettings { browser_path: None };
    assert_eq!(settings(&mut ws, 4, clear).await, None);
}
