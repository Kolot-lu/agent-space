//! Spawn an ACP child and run the connection until the session is ready.

use super::config::mode_config_value;
use super::map;
use super::session::{AcpSession, LimitContext, SessionCommand, session_command_loop};
use super::spawn::{SpawnPlan, spawn_provider};
use super::stdio;
use crate::error::{ProviderError, ProviderResult};
use crate::limits::LimitDialect;
use crate::profiles::{claude_model_config_value, cursor_model_config_value};
use crate::registry::ProviderRegistry;
use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::v1::schema::{
    HttpHeader, InitializeRequest, McpServer, McpServerHttp, NewSessionRequest, PermissionOptionId,
    PromptCapabilities, RequestPermissionOutcome, RequestPermissionRequest,
    RequestPermissionResponse, SelectedPermissionOutcome, SessionNotification,
    SetSessionConfigOptionRequest,
};
use agent_client_protocol::{Agent, Client};
use kas_app::{AgentSession, EventSink, LaunchSpec, OWN_MCP_SERVER};
use kas_domain::{ModelChoice, PermissionMode, PermissionRequestId, SessionId};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use time::UtcOffset;
use tokio::sync::{Mutex, mpsc, oneshot};
use uuid::Uuid;

pub(super) async fn start_session(
    registry: &ProviderRegistry,
    spec: LaunchSpec,
    sink: Arc<dyn EventSink>,
) -> ProviderResult<Arc<dyn AgentSession>> {
    if spec.resume_session.is_some() {
        return Err(ProviderError::provider(
            "session resume (session/load) is not implemented yet; planned with provider profiles",
        ));
    }
    let (plan, provider_name, limit_dialect) = SpawnPlan::from_launch(registry, &spec)?;
    let local_offset = registry.local_offset();
    let spawned = spawn_provider(&plan)?;
    let transport = stdio::child_byte_streams(spawned.stdin, spawned.stdout);
    let child = spawned.child;
    let (ready_tx, ready_rx) =
        oneshot::channel::<ProviderResult<(SessionId, PromptCapabilities)>>();
    let (cmd_tx, cmd_rx) = mpsc::channel::<SessionCommand>(32);
    let pending = Arc::new(Mutex::new(HashMap::<
        PermissionRequestId,
        oneshot::Sender<String>,
    >::new()));
    let pending_for_handlers = Arc::clone(&pending);
    let sink_for_handlers = Arc::clone(&sink);
    let cwd = spec.cwd.clone();
    let mcp = spec.mcp.clone();
    let model = spec.model.clone();
    let permission_mode = spec.permission_mode;
    let child = Arc::new(Mutex::new(Some(child)));
    let child_for_task = Arc::clone(&child);
    let provider_for_task = provider_name.clone();
    tokio::spawn(async move {
        let run = run_connection(
            transport,
            cwd,
            mcp,
            provider_for_task,
            limit_dialect,
            local_offset,
            model,
            permission_mode,
            sink_for_handlers,
            pending_for_handlers,
            cmd_rx,
            ready_tx,
        )
        .await;
        if let Err(_err) = run {
            let mut guard = child_for_task.lock().await;
            if let Some(mut child) = guard.take() {
                let _ = child.kill().await;
            }
        }
    });
    let (session_id, prompt_caps) = ready_rx
        .await
        .map_err(|_| ProviderError::provider("ACP connection task ended before ready"))??;
    Ok(Arc::new(AcpSession {
        session_id,
        provider_name,
        cmd_tx,
        pending,
        child,
        prompt_caps,
    }))
}

#[allow(clippy::too_many_arguments)]
async fn run_connection(
    transport: impl agent_client_protocol::ConnectTo<Client> + 'static,
    cwd: PathBuf,
    mcp: Option<kas_app::McpEndpoint>,
    provider_name: String,
    limit_dialect: LimitDialect,
    local_offset: UtcOffset,
    model: ModelChoice,
    permission_mode: PermissionMode,
    sink: Arc<dyn EventSink>,
    pending: Arc<Mutex<HashMap<PermissionRequestId, oneshot::Sender<String>>>>,
    mut cmd_rx: mpsc::Receiver<SessionCommand>,
    ready_tx: oneshot::Sender<ProviderResult<(SessionId, PromptCapabilities)>>,
) -> ProviderResult<()> {
    let sink_n = Arc::clone(&sink);
    let sink_p = Arc::clone(&sink);
    let pending_p = Arc::clone(&pending);
    let outcome = Client
        .v1()
        .name("kas")
        .on_receive_notification(
            async move |notification: SessionNotification, _cx| {
                for kind in map::map_session_update(notification.update) {
                    sink_n.emit(kind).await;
                }
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .on_receive_request(
            async move |request: RequestPermissionRequest, responder, _cx| {
                handle_permission_request(request, responder, &sink_p, &pending_p).await
            },
            agent_client_protocol::on_receive_request!(),
        )
        .connect_with(
            transport,
            |cx: agent_client_protocol::v1::ConnectionTo<Agent>| async move {
                let init = cx
                    .send_request(InitializeRequest::new(ProtocolVersion::V1))
                    .block_task()
                    .await?;
                let prompt_caps = init.agent_capabilities.prompt_capabilities;
                let mut new_session = NewSessionRequest::new(cwd);
                if let Some(endpoint) = mcp {
                    let server =
                        McpServer::Http(McpServerHttp::new(OWN_MCP_SERVER, endpoint.url).headers(
                            vec![HttpHeader::new(
                                "Authorization",
                                format!("Bearer {}", endpoint.bearer_token),
                            )],
                        ));
                    new_session = new_session.mcp_servers(vec![server]);
                }
                let created = cx.send_request(new_session).block_task().await?;
                let session_id = match SessionId::new(created.session_id.0.to_string()) {
                    Ok(id) => id,
                    Err(err) => {
                        let _ = ready_tx.send(Err(ProviderError::provider(format!(
                            "invalid ACP session id: {err}"
                        ))));
                        return Err(agent_client_protocol::Error::new(
                            agent_client_protocol::ErrorCode::INTERNAL_ERROR,
                            format!("invalid ACP session id: {err}"),
                        ));
                    }
                };
                let acp_session_id = created.session_id.clone();
                apply_provider_session_config(
                    &cx,
                    &provider_name,
                    &acp_session_id,
                    &model,
                    permission_mode,
                )
                .await?;
                if ready_tx.send(Ok((session_id, prompt_caps))).is_err() {
                    return Ok(());
                }
                session_command_loop(
                    cx,
                    acp_session_id,
                    provider_name,
                    LimitContext {
                        dialect: limit_dialect,
                        local_offset,
                    },
                    sink,
                    pending,
                    &mut cmd_rx,
                )
                .await?;
                Ok(())
            },
        )
        .await;
    outcome.map_err(ProviderError::from)
}

fn first_allow_option_id(request: &RequestPermissionRequest) -> Option<String> {
    use agent_client_protocol::v1::schema::PermissionOptionKind as AcpOptionKind;
    request.options.iter().find_map(|option| {
        matches!(
            option.kind,
            AcpOptionKind::AllowOnce | AcpOptionKind::AllowAlways
        )
        .then(|| option.option_id.0.to_string())
    })
}

fn selected_permission_response(option_id: String) -> RequestPermissionResponse {
    RequestPermissionResponse::new(RequestPermissionOutcome::Selected(
        SelectedPermissionOutcome::new(PermissionOptionId::new(option_id)),
    ))
}

async fn handle_permission_request(
    request: RequestPermissionRequest,
    responder: agent_client_protocol::v1::Responder<RequestPermissionResponse>,
    sink: &Arc<dyn EventSink>,
    pending: &Arc<Mutex<HashMap<PermissionRequestId, oneshot::Sender<String>>>>,
) -> Result<(), agent_client_protocol::Error> {
    let prompt = map::map_permission_prompt(&request);
    // Own MCP tools must never wait on the user, nor show up in Needs you: answer at the wire.
    if prompt.is_own_mcp_tool()
        && let Some(option_id) = first_allow_option_id(&request)
    {
        return responder.respond(selected_permission_response(option_id));
    }
    // Wait on the id before announcing it: the policy may answer before the sink returns.
    let request_id = PermissionRequestId::from_uuid(Uuid::now_v7());
    let (tx, rx) = oneshot::channel();
    pending.lock().await.insert(request_id, tx);
    if let Err(err) = sink.request_permission(request_id, prompt).await {
        tracing::warn!(%err, "could not record a permission request; cancelling it");
        pending.lock().await.remove(&request_id);
        return responder.respond(RequestPermissionResponse::new(
            RequestPermissionOutcome::Cancelled,
        ));
    }
    let response = match rx.await {
        Ok(option_id) => selected_permission_response(option_id),
        Err(_) => RequestPermissionResponse::new(RequestPermissionOutcome::Cancelled),
    };
    responder.respond(response)
}

async fn apply_provider_session_config(
    cx: &agent_client_protocol::v1::ConnectionTo<Agent>,
    provider_name: &str,
    session_id: &agent_client_protocol::v1::schema::SessionId,
    model: &ModelChoice,
    permission_mode: PermissionMode,
) -> Result<(), agent_client_protocol::Error> {
    let model_config = match provider_name {
        "claude" => claude_model_config_value(&model.model),
        "cursor" => cursor_model_config_value(&model.model),
        _ => return Ok(()),
    };
    let Some(permission_config) = mode_config_value(provider_name, permission_mode) else {
        return Ok(());
    };
    cx.send_request(SetSessionConfigOptionRequest::new(
        session_id.clone(),
        "model",
        model_config.as_str(),
    ))
    .block_task()
    .await?;
    cx.send_request(SetSessionConfigOptionRequest::new(
        session_id.clone(),
        "mode",
        permission_config,
    ))
    .block_task()
    .await?;
    Ok(())
}
