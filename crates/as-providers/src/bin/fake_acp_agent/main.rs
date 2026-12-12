//! Scripted ACP agent for tests: replays JSON turn scripts over stdio.
//!
//! # Script path
//!
//! Pass a JSON file as the first argv, or set `FAKE_ACP_SCRIPT` to its path.
//! See [`script`] for the JSON schema.

mod script;
mod turn;

use agent_client_protocol::v1::schema::{
    AgentCapabilities, CancelNotification, InitializeRequest, InitializeResponse,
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
            async move |_request: NewSessionRequest, responder, _cx| {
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
