//! Seeded secret values stay out of SQLite, DTOs and event JSON.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod steps;

use kas_mcp::ToolsetKind;
use kas_protocol::{
    AgentKind, Command, CommandOutput, ProjectId, RequestId, SecretScopeDto, SensitiveString,
};
use kas_server::testing::{connect, send_request};
use std::collections::VecDeque;

pub(super) const VALUE: &str = "fake-e2e-redact-value";
pub(super) const MASK: &str = "‹secret:E2E_TOKEN›";

pub(super) struct Ui<'a> {
    pub(super) ws: &'a mut kas_server::testing::WsStream,
    pub(super) project: ProjectId,
    pub(super) req: &'a mut u32,
    pub(super) backlog: &'a mut VecDeque<kas_protocol::ServerMessage>,
    pub(super) seen: &'a mut Vec<String>,
}

#[tokio::test]
async fn seeded_value_is_absent_from_store_and_ui() {
    let data = tempfile::tempdir().expect("data");
    let script = data.path().join("script.json");
    crate::common::write_script(&script, &leak_script());
    let relay = crate::common::start_relay_with(crate::common::compose_options_with_script(
        data.path().to_path_buf(),
        "ui-token",
        Some(script),
    ))
    .await;
    let mut ws = connect(&format!("ws://{}/ui", relay.addr)).await;
    crate::common::hello_and_welcome(&mut ws, "ui-token").await;
    let (git, project) = crate::common::create_project(&mut ws, "redact").await;
    let mut seen = Vec::new();
    let mut backlog = VecDeque::new();
    let mut req = 20;
    let mut ui = Ui {
        ws: &mut ws,
        project: project.clone(),
        req: &mut req,
        backlog: &mut backlog,
        seen: &mut seen,
    };
    create_secret(&mut ui).await;
    let (coord_token, worker, worker_token) = spawn_agents(&relay, &mut ui).await;
    steps::assign_and_echo(&relay, &mut ui, &coord_token, &worker).await;
    steps::finish_work(&relay, &mut ui, git.path(), &worker_token).await;
    drop(ui);
    crate::common::sqlite_omits(data.path(), &[VALUE]);
    for frame in &seen {
        assert!(!frame.contains(VALUE), "{frame}");
    }
}

fn leak_script() -> serde_json::Value {
    serde_json::json!({
        "session_id": "fake-redact",
        "turns": [
            {
                "on_prompt_contains": "You coordinate coding agents",
                "updates": crate::common::echo_mcp_token_updates(),
            },
            {
                "on_prompt_contains": "echo-mcp-token",
                "updates": crate::common::echo_mcp_token_updates(),
            },
            {
                "on_prompt_contains": "leak-now",
                "updates": [
                    {"type": "assistant_text", "text": format!("echo {VALUE}")},
                    {"type": "tool_result", "text": format!("tool {VALUE}")},
                    {"type": "turn_finished", "stop_reason": "end_turn"},
                ],
            },
        ],
    })
}

async fn create_secret(ui: &mut Ui<'_>) {
    *ui.req += 1;
    let output = crate::common::request_output_seen(
        ui.ws,
        RequestId(*ui.req),
        Command::CreateSecret {
            project: ui.project.clone(),
            name: "E2E_TOKEN".into(),
            description: "e2e".into(),
            scope: SecretScopeDto::Project,
            env: "default".into(),
            value: SensitiveString::new(VALUE),
            roles: None,
        },
        ui.backlog,
        ui.seen,
    )
    .await;
    ui.seen
        .push(serde_json::to_string(&output).expect("secret json"));
}

async fn spawn_agents(
    relay: &crate::common::RelayServer,
    ui: &mut Ui<'_>,
) -> (String, kas_protocol::Agent, String) {
    let (coord_token, _) =
        crate::common::start_coordinator(ui.ws, &ui.project, ui.req, ui.backlog).await;
    *ui.req += 1;
    send_request(
        ui.ws,
        RequestId(*ui.req),
        Command::SpawnAgent {
            project: ui.project.clone(),
            agent: crate::common::relay_agent("hand", AgentKind::Worker),
        },
    )
    .await;
    let worker =
        match crate::common::await_response_seen(ui.ws, RequestId(*ui.req), ui.backlog, ui.seen)
            .await
        {
            CommandOutput::Agent { agent } => agent,
            other => panic!("spawn: {other:?}"),
        };
    *ui.req += 1;
    let worker_token =
        crate::common::echo_mcp_token(ui.ws, RequestId(*ui.req), &worker.id, ui.backlog).await;
    crate::common::insert_mcp_token(
        relay,
        &worker_token,
        &ui.project,
        worker.id.as_str(),
        ToolsetKind::Worker,
    );
    (coord_token, worker, worker_token)
}
