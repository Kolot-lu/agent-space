//! Scripted ACP agent for tests: replays JSON turn scripts over stdio.
//!
//! # Script path
//!
//! Pass a JSON file as the first argv, or set `FAKE_ACP_SCRIPT` to its path.
//! See [`script`] for the JSON schema. See [`sleeper`] for the tree-kill test hook.

mod compaction;
mod load;
mod quota;
mod script;
mod sleeper;
mod steer;
mod turn;

use agent_client_protocol::v1::schema::{
    AgentCapabilities, CancelNotification, InitializeRequest, InitializeResponse,
    LoadSessionRequest, McpServer, NewSessionRequest, NewSessionResponse, PromptCapabilities,
    PromptRequest, PromptResponse, QuotaStatusRequest, SessionConfigOption, SessionId,
    SetSessionConfigOptionRequest, SetSessionConfigOptionResponse, Usage,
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
    sleeper::start_if_requested();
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
    let state_init = Arc::clone(&state);
    let state_new = Arc::clone(&state);
    let state_prompt = Arc::clone(&state);
    let state_cancel = Arc::clone(&state);
    let state_config = Arc::clone(&state);
    let state_quota = Arc::clone(&state);
    Agent
        .v1()
        .name("fake-acp-agent")
        .on_receive_request(
            async move |initialize: InitializeRequest, responder, _cx| {
                handle_initialize(&state_init, &initialize, responder)
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: NewSessionRequest,
                        responder,
                        cx: agent_client_protocol::v1::ConnectionTo<Client>| {
                handle_new_session(&state_new, request, responder, &cx).await
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: LoadSessionRequest,
                        responder,
                        cx: agent_client_protocol::v1::ConnectionTo<Client>| {
                record_session_mcp(&request.mcp_servers);
                record_session_dirs("load", &request.additional_directories);
                load::handle_load(&request, responder, &cx)
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: QuotaStatusRequest, responder, _cx| {
                // Forget the responder so quota/status never answers without blocking
                // the agent's receive loop (pending().await would starve prompts).
                if state_quota.script.hang_on_quota_status {
                    std::mem::forget(responder);
                    return Ok(());
                }
                quota::handle_quota_status(&state_quota, request, responder)
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(steer::handle, agent_client_protocol::on_receive_request!())
        .on_receive_request(
            async move |request: SetSessionConfigOptionRequest, responder, _cx| {
                handle_set_config(Arc::clone(&state_config), request, responder).await
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: PromptRequest,
                        responder,
                        cx: agent_client_protocol::v1::ConnectionTo<Client>| {
                append_prompt_log();
                load::record_prompt(&request.session_id.0, &turn::prompt_text(&request));
                // Run outside the receive handler so cancel/permission can be dispatched.
                let state = Arc::clone(&state_prompt);
                let connection = cx.clone();
                cx.spawn(async move {
                    let _open = steer::TurnOpen::enter();
                    let (stop, usage) = run_prompt_turn(state, request, connection).await?;
                    responder.respond(prompt_response(stop, usage.as_ref()))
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

fn handle_initialize(
    state: &AgentState,
    initialize: &InitializeRequest,
    responder: agent_client_protocol::v1::Responder<InitializeResponse>,
) -> Result<()> {
    if let Some(message) = &state.script.refuse_initialize {
        return responder
            .respond_with_error(agent_client_protocol::Error::new(-32600, message.clone()));
    }
    responder.respond(
        InitializeResponse::new(initialize.protocol_version)
            .agent_capabilities(agent_capabilities(&state.script))
            .meta(steer::initialize_meta(&state.script)),
    )
}

async fn handle_new_session(
    state: &AgentState,
    request: NewSessionRequest,
    responder: agent_client_protocol::v1::Responder<NewSessionResponse>,
    cx: &agent_client_protocol::v1::ConnectionTo<Client>,
) -> Result<()> {
    *state.mcp_bearer_token.lock().await = extract_bearer_token(&request);
    record_session_mcp(&request.mcp_servers);
    record_session_dirs("new", &request.additional_directories);
    if let Some(message) = &state.script.refuse_session_new {
        return responder
            .respond_with_error(agent_client_protocol::Error::new(-32600, message.clone()));
    }
    if state.script.hang_on_session_new {
        std::future::pending::<()>().await;
    }
    load::record_session(&state.script.session_id);
    let session_id = SessionId::new(state.script.session_id.as_str());
    let mut response = NewSessionResponse::new(session_id);
    if let Some(extra) = &state.script.session_new
        && let Some(options) = extra.get("configOptions")
        && let Ok(parsed) = serde_json::from_value::<Vec<SessionConfigOption>>(options.clone())
    {
        response = response.config_options(parsed);
    }
    responder.respond(response)?;
    quota::send_update_after_session_new(&state.script, cx)
}

fn prompt_response(
    stop: agent_client_protocol::v1::schema::StopReason,
    usage: Option<&script::UsageScript>,
) -> PromptResponse {
    let response = PromptResponse::new(stop);
    let Some(usage) = usage else {
        return response;
    };
    let total = usage
        .input
        .saturating_add(usage.output)
        .saturating_add(usage.cache_read)
        .saturating_add(usage.cache_write);
    response.usage(
        Usage::new(total, usage.input, usage.output)
            .cached_read_tokens(usage.cache_read)
            .cached_write_tokens(usage.cache_write),
    )
}

fn agent_capabilities(script: &script::Script) -> AgentCapabilities {
    let mut capabilities = AgentCapabilities::new().load_session(load::enabled());
    if let Some(prompt) = &script.prompt_capabilities {
        capabilities = capabilities.prompt_capabilities(
            PromptCapabilities::new()
                .image(prompt.image)
                .embedded_context(prompt.embedded_context),
        );
    }
    if let Some(quota) = quota::quota_capabilities(script) {
        capabilities = capabilities.quota(quota);
    }
    capabilities
}

async fn handle_set_config(
    state: Arc<AgentState>,
    request: SetSessionConfigOptionRequest,
    responder: agent_client_protocol::v1::Responder<SetSessionConfigOptionResponse>,
) -> Result<()> {
    // Allow the session-start model+mode pair to complete; hang only on later updates.
    // Forget the responder so the client waits forever without blocking this agent's
    // receive loop (a `pending().await` here would starve permission answers).
    if state.script.hang_on_set_config_option {
        let prior = state.config_options.lock().await.len();
        if prior >= 2 {
            std::mem::forget(responder);
            return Ok(());
        }
    }
    let config_id = request.config_id.0.to_string();
    let value = request
        .value
        .as_value_id()
        .map_or_default(|id| id.0.to_string());
    state
        .config_options
        .lock()
        .await
        .push((config_id.clone(), value.clone()));
    append_config_log(&config_id, &value);
    responder.respond(SetSessionConfigOptionResponse::new(Vec::new()))
}

/// When `FAKE_ACP_CONFIG_LOG` is set, appends one JSON line per `session/set_config_option`.
fn append_config_log(config_id: &str, value: &str) {
    let line = format!(
        "{{\"configId\":{},\"value\":{}}}\n",
        serde_json::to_string(config_id).unwrap_or_else(|_| "\"\"".into()),
        serde_json::to_string(value).unwrap_or_else(|_| "\"\"".into()),
    );
    append_env_bytes("FAKE_ACP_CONFIG_LOG", line.as_bytes());
}

/// Records `session/new` and `session/load` MCP servers for tests.
fn record_session_mcp(servers: &[McpServer]) {
    let line = match serde_json::to_string(servers) {
        Ok(text) => format!("{text}\n"),
        Err(_) => return,
    };
    append_env_bytes("FAKE_ACP_MCP_LOG", line.as_bytes());
    if let Some(path) = data_dir_mcp_log() {
        append_path_bytes(&path, line.as_bytes());
    }
}

/// When `FAKE_ACP_DIRS_LOG` is set, appends `<method> <json dirs>` per session setup request.
fn record_session_dirs(method: &str, dirs: &[PathBuf]) {
    let json = serde_json::to_string(dirs).unwrap_or_default();
    append_env_bytes("FAKE_ACP_DIRS_LOG", format!("{method} {json}\n").as_bytes());
}

/// Daemon tests keep the fake script next to `kas.db`; write the MCP log there.
fn data_dir_mcp_log() -> Option<PathBuf> {
    let script = resolve_script_path().ok()?;
    let dir = script.parent()?;
    dir.join("kas.db")
        .is_file()
        .then(|| script.with_extension("mcp.jsonl"))
}

fn append_path_bytes(path: &std::path::Path, bytes: &[u8]) {
    let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    else {
        return;
    };
    let _ = file.write_all(bytes);
}

/// When `FAKE_ACP_PROMPT_LOG` is set, appends one line per `session/prompt` (discovery must not).
fn append_prompt_log() {
    append_env_bytes("FAKE_ACP_PROMPT_LOG", b"prompt\n");
}

pub(crate) fn append_env_bytes(env: &str, bytes: &[u8]) {
    let Some(path) = std::env::var_os(env).map(PathBuf::from) else {
        return;
    };
    append_path_bytes(&path, bytes);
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
