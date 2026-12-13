//! Scripted ACP agent for tests: replays JSON turn scripts over stdio.
//!
//! # Script path
//!
//! Pass a JSON file as the first argv, or set `FAKE_ACP_SCRIPT` to its path.
//! See [`script`] for the JSON schema.

mod script;
mod turn;

use agent_client_protocol::v1::schema::{
    AgentCapabilities, CancelNotification, InitializeRequest, InitializeResponse, McpServer,
    NewSessionRequest, NewSessionResponse, PromptRequest, PromptResponse, SessionId,
    SetSessionConfigOptionRequest, SetSessionConfigOptionResponse,
};
use agent_client_protocol::{Agent, Client, Result, Stdio};
use script::{load_script, resolve_script_path};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::Mutex;
use turn::{AgentState, run_prompt_turn};

#[tokio::main]
async fn main() -> Result<()> {
    let script_path = match resolve_script_path() {
        Ok(path) => path,
        Err(message) => {
            let _ = writeln!(std::io::stderr(), "{message}");
            std::process::exit(2);
        }
    };
    let loaded = load_script(&script_path).unwrap_or_else(|err| {
        let _ = writeln!(std::io::stderr(), "failed to load script: {err}");
        std::process::exit(2);
    });
    let turn_count = loaded.turns.len();
    let state = Arc::new(AgentState {
        script: loaded,
        used_turns: Mutex::new(vec![false; turn_count]),
        cancelled: AtomicBool::new(false),
        mcp_bearer_token: Mutex::new(None),
        config_options: Mutex::new(Vec::new()),
    });
    let state_new = Arc::clone(&state);
    let state_prompt = Arc::clone(&state);
    let state_cancel = Arc::clone(&state);
    let state_config = Arc::clone(&state);
    Agent
        .v1()
        .name("fake-acp-agent")
        .on_receive_request(
            async move |initialize: InitializeRequest, responder, _cx| {
                responder.respond(
                    InitializeResponse::new(initialize.protocol_version)
                        .agent_capabilities(AgentCapabilities::new()),
                )
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: NewSessionRequest, responder, _cx| {
                *state_new.mcp_bearer_token.lock().await = extract_bearer_token(&request);
                let session_id = SessionId::new(state_new.script.session_id.as_str());
                responder.respond(NewSessionResponse::new(session_id))
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: SetSessionConfigOptionRequest, responder, _cx| {
                let config_id = request.config_id.0.to_string();
                let value = request
                    .value
                    .as_value_id()
                    .map_or_default(|id| id.0.to_string());
                state_config
                    .config_options
                    .lock()
                    .await
                    .push((config_id.clone(), value.clone()));
                append_config_log(&config_id, &value);
                responder.respond(SetSessionConfigOptionResponse::new(Vec::new()))
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: PromptRequest,
                        responder,
                        cx: agent_client_protocol::v1::ConnectionTo<Client>| {
                // Run outside the receive handler so cancel/permission can be dispatched.
                let state = Arc::clone(&state_prompt);
                let connection = cx.clone();
                cx.spawn(async move {
                    let stop = run_prompt_turn(state, request, connection).await?;
                    responder.respond(PromptResponse::new(stop))
                })
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_notification(
            async move |_notification: CancelNotification, _cx| {
                state_cancel.cancelled.store(true, Ordering::SeqCst);
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .connect_to(Stdio::new())
        .await
}

/// When `FAKE_ACP_CONFIG_LOG` is set, appends one JSON line per `session/set_config_option`.
fn append_config_log(config_id: &str, value: &str) {
    let Some(path) = std::env::var_os("FAKE_ACP_CONFIG_LOG").map(PathBuf::from) else {
        return;
    };
    let line = format!(
        "{{\"configId\":{},\"value\":{}}}\n",
        serde_json::to_string(config_id).unwrap_or_else(|_| "\"\"".into()),
        serde_json::to_string(value).unwrap_or_else(|_| "\"\"".into()),
    );
    let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    else {
        return;
    };
    let _ = file.write_all(line.as_bytes());
}

/// Pulls the `Authorization: Bearer <token>` header out of the first HTTP MCP server entry, if
/// `session/new` carried one. Lets a test verify the real credential (see
/// `UpdateScript::EchoMcpToken`) instead of reaching into the daemon's token registry.
fn extract_bearer_token(request: &NewSessionRequest) -> Option<String> {
    request.mcp_servers.iter().find_map(|server| {
        let McpServer::Http(http) = server else {
            return None;
        };
        http.headers
            .iter()
            .find(|header| header.name.eq_ignore_ascii_case("authorization"))
            .and_then(|header| header.value.strip_prefix("Bearer "))
            .map(str::to_owned)
    })
}
