//! WebSocket client smoke tests for `/ui`.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

pub(crate) use kas_app::PermissionPrompt;
pub(crate) use kas_app::testing::{FakeConnector, write_bare_git_dir};
pub(crate) use kas_domain::{
    AgentEventKind, AgentId as DomainAgentId, MessageKind, PermissionOption, PermissionOptionKind,
    Recipient, Sender,
};
pub(crate) use kas_protocol::{
    AgentStatus, ClientMessage, Command, CommandOutput, ErrorCode, Event, Outcome,
    PROTOCOL_VERSION, PermissionMode, PermissionStatus, RequestId, ServerMessage,
};
pub(crate) use kas_server::testing::{
    UiHarness, connect, create_project_and_await_list, create_spawn_and_list_idle,
    expect_project_response, expect_success, expect_welcome, hello_message, recv_server,
    recv_server_timeout, sample_new_agent, send_client, send_request, serve_ui,
};
pub(crate) use std::sync::Arc;

pub(crate) fn make_git_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(dir.path(), "main");
    dir
}

pub(crate) async fn serve(token: &str) -> UiHarness {
    serve_ui(token, Arc::new(FakeConnector::new())).await
}

pub(crate) fn hello(token: &str, protocol_version: u32) -> ClientMessage {
    if protocol_version == PROTOCOL_VERSION {
        return hello_message(token, "kas-server-test");
    }
    ClientMessage::Hello {
        protocol_version,
        token: token.to_owned(),
        client: "kas-server-test".into(),
    }
}

pub(crate) fn allow_options() -> Vec<PermissionOption> {
    vec![
        PermissionOption {
            id: "allow".into(),
            label: "allow once".into(),
            kind: PermissionOptionKind::AllowOnce,
        },
        PermissionOption {
            id: "reject".into(),
            label: "reject once".into(),
            kind: PermissionOptionKind::RejectOnce,
        },
    ]
}

/// Sends prompt text to `agent` and asserts it was delivered to the live session, not queued.
pub(crate) async fn send_input_sent(
    ws: &mut kas_server::testing::WsStream,
    id: u32,
    agent: &kas_protocol::AgentId,
    text: &str,
    attachments: Vec<kas_protocol::AttachmentId>,
) {
    let command = Command::SendInput {
        agent: agent.clone(),
        text: text.into(),
        attachments,
    };
    send_request(ws, RequestId(id), command).await;
    match expect_success(ws, RequestId(id)).await {
        Outcome::Success {
            output: CommandOutput::PromptDelivery { delivery },
        } => assert_eq!(delivery, kas_protocol::PromptDelivery::Sent),
        other => panic!("expected PromptDelivery, got {other:?}"),
    }
}

pub(crate) async fn assert_rejected(ws: &mut kas_server::testing::WsStream, code: ErrorCode) {
    let ServerMessage::Rejected { error } = recv_server(ws).await else {
        panic!("expected Rejected frame");
    };
    assert_eq!(error.code, code);
}

/// Waits (up to `secs`) for the `Done` response to `id` and for an event `pick` accepts.
pub(crate) async fn wait_done_and_event<T>(
    ws: &mut kas_server::testing::WsStream,
    id: RequestId,
    secs: u64,
    mut pick: impl FnMut(Event) -> Option<T>,
) -> T {
    let mut done = false;
    let mut picked = None;
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(secs);
    while !(done && picked.is_some()) {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        let Some(frame) = recv_server_timeout(ws, remaining).await else {
            panic!("missing response {id:?} or the awaited event");
        };
        match frame {
            ServerMessage::Response {
                id: got,
                outcome:
                    Outcome::Success {
                        output: CommandOutput::Done,
                    },
            } if got == id => done = true,
            ServerMessage::Response { id: got, outcome } if got == id => {
                panic!("command failed: {outcome:?}")
            }
            ServerMessage::Event { event } => {
                if let Some(value) = pick(event) {
                    picked = Some(value);
                }
            }
            _ => {}
        }
    }
    picked.expect("event")
}

/// Loads the stored project behind a protocol project id.
pub(crate) async fn load_project(
    harness: &UiHarness,
    project: &kas_protocol::ProjectId,
) -> kas_domain::Project {
    let id = <kas_domain::ProjectId as std::str::FromStr>::from_str(project.as_str())
        .expect("project id");
    harness
        .deps
        .projects
        .get(id)
        .await
        .expect("load")
        .expect("project")
}

pub(crate) async fn connect_with_idle_agent(
    token: &str,
) -> (
    kas_server::testing::WsStream,
    UiHarness,
    tempfile::TempDir,
    kas_protocol::Agent,
) {
    let (mut ws, harness) = connect_welcomed(token).await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let agent = create_spawn_and_list_idle(&mut ws, path, sample_new_agent()).await;
    (ws, harness, git, agent)
}

pub(crate) async fn create_project(
    ws: &mut kas_server::testing::WsStream,
    name: &str,
    path: String,
) -> kas_protocol::ProjectId {
    send_request(
        ws,
        RequestId(1),
        Command::CreateProject {
            name: name.to_owned(),
            path,
            description: None,
            icon: None,
        },
    )
    .await;
    expect_project_response(ws, RequestId(1)).await
}

pub(crate) async fn connect_welcomed(token: &str) -> (kas_server::testing::WsStream, UiHarness) {
    let harness = serve(token).await;
    let mut ws = connect(&harness.url).await;
    send_client(&mut ws, &hello(token, PROTOCOL_VERSION)).await;
    expect_welcome(&mut ws).await;
    (ws, harness)
}

pub(crate) fn parse_domain_agent_id(id: &kas_protocol::AgentId) -> DomainAgentId {
    id.as_str().parse().expect("agent id")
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

#[path = "ws_client/account_usage.rs"]
mod account_usage;
#[path = "ws_client/archive.rs"]
mod archive;
#[path = "ws_client/attachments.rs"]
mod attachments;
#[path = "ws_client/autonomy.rs"]
mod autonomy;
#[path = "ws_client/changesets.rs"]
mod changesets;
#[path = "ws_client/changesets_helpers.rs"]
mod changesets_helpers;
#[path = "ws_client/changesets_scope.rs"]
mod changesets_scope;
#[path = "ws_client/commands.rs"]
mod commands;
#[path = "ws_client/commands_scope.rs"]
mod commands_scope;
#[path = "ws_client/concurrency.rs"]
mod concurrency;
#[path = "ws_client/context.rs"]
mod context;
#[path = "ws_client/events.rs"]
mod events;
#[path = "ws_client/feed.rs"]
mod feed;
#[path = "ws_client/flow.rs"]
mod flow;
#[path = "ws_client/forge.rs"]
mod forge;
#[path = "ws_client/git_setup.rs"]
mod git_setup;
#[path = "ws_client/handshake.rs"]
mod handshake;
#[path = "ws_client/limits.rs"]
mod limits;
pub(crate) mod maintenance;
#[path = "ws_client/memory.rs"]
mod memory;
#[path = "ws_client/merge_queue.rs"]
mod merge_queue;
#[path = "ws_client/messages.rs"]
mod messages;
#[path = "ws_client/model_switch.rs"]
mod model_switch;
#[path = "ws_client/notify.rs"]
mod notify;
#[path = "ws_client/onboarding_status.rs"]
mod onboarding_status;
#[path = "ws_client/overlaps.rs"]
mod overlaps;
#[path = "ws_client/permissions.rs"]
mod permissions;
#[path = "ws_client/plan.rs"]
mod plan;
#[path = "ws_client/preview.rs"]
mod preview;
#[path = "ws_client/prompt_queue.rs"]
mod prompt_queue;
#[path = "ws_client/questions.rs"]
mod questions;
#[path = "ws_client/repo_files.rs"]
mod repo_files;
#[path = "ws_client/resources.rs"]
mod resources;
#[path = "ws_client/rules/mod.rs"]
mod rules;
#[path = "ws_client/secrets.rs"]
mod secrets;
#[path = "ws_client/sessions.rs"]
mod sessions;
#[path = "ws_client/shutdown.rs"]
mod shutdown;
#[path = "ws_client/stats.rs"]
mod stats;
#[path = "ws_client/storage.rs"]
mod storage;
#[path = "ws_client/templates.rs"]
mod templates;
#[path = "ws_client/timeline.rs"]
mod timeline;
#[path = "ws_client/tooling.rs"]
mod tooling;
#[path = "ws_client/tooling_json.rs"]
mod tooling_json;
#[path = "ws_client/tooling_skills.rs"]
mod tooling_skills;
#[path = "ws_client/transfer.rs"]
mod transfer;
mod update;
#[path = "ws_client/usage.rs"]
mod usage;
