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
};
use agent_client_protocol::{Agent, Client, Result, Stdio};
use script::{load_script, resolve_script_path};
use std::io::Write;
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
    });
    let state_new = Arc::clone(&state);
    let state_prompt = Arc::clone(&state);
    let state_cancel = Arc::clone(&state);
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
