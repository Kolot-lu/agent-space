//! Spawn an ACP child and run the connection until the session is ready.

use super::config::mode_config_value;
use super::map;
use super::permission::handle_permission_request;
use super::quota;
use super::session::{
    AcpSession, LimitContext, SessionCommand, SessionLoopCtx, session_command_loop,
};
use super::spawn::{SpawnPlan, spawn_provider};
use super::stdio;
use crate::error::{ProviderError, ProviderResult};
use crate::limits::LimitDialect;
use crate::profile::{ModeConfigMap, ModelConfigStyle};
use crate::registry::ProviderRegistry;
use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::v1::schema::{
    ClientCapabilities, ClientSessionCapabilities, CompactionCapabilities, InitializeRequest,
    NewSessionRequest, PromptCapabilities, QuotaStatusUpdateNotification, RequestPermissionRequest,
    SessionNotification, SetSessionConfigOptionRequest,
};
use agent_client_protocol::{Agent, Client};
use kas_app::{AgentSession, EventSink, LaunchSpec};
use kas_domain::{ModelChoice, PermissionMode, PermissionRequestId, SessionId};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use time::UtcOffset;
use tokio::sync::{Mutex, mpsc, oneshot};

pub(super) async fn start_session(
    registry: &ProviderRegistry,
    spec: LaunchSpec,
    sink: Arc<dyn EventSink>,
    quota_refresh: Duration,
) -> ProviderResult<Arc<dyn AgentSession>> {
    if spec.resume_session.is_some() {
        return Err(ProviderError::provider(
            "session resume (session/load) is not implemented yet; planned with provider profiles",
        ));
    }
    let (plan, provider_name, limit_dialect) = SpawnPlan::from_launch(registry, &spec)?;
    let profile = registry.get(&spec.model.provider)?;
    let mode_map = profile.mode_config();
    let model_style = profile.model_config();
    let additional_directories = crate::profile::session_additional_directories(
        profile,
        &[spec.extra_dirs.as_slice(), spec.read_dirs.as_slice()].concat(),
    );
    let local_offset = registry.local_offset();
    let spawned = spawn_provider(&plan)?;
    let transport = stdio::child_byte_streams(spawned.stdin, spawned.stdout);
    let pid = spawned.child.id();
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
    let mcp_servers = super::mcp::session_mcp_servers(&spec);
    let model = spec.model.clone();
    let permission_mode = spec.permission_mode;
    let child = Arc::new(Mutex::new(Some(child)));
    let child_for_task = Arc::clone(&child);
    let provider_for_task = provider_name.clone();
    tokio::spawn(async move {
        let run = run_connection(
            transport,
            cwd,
            mcp_servers,
            additional_directories,
            provider_for_task,
            mode_map,
            model_style,
            limit_dialect,
            local_offset,
            model,
            permission_mode,
            sink_for_handlers,
            pending_for_handlers,
            cmd_rx,
            ready_tx,
            quota_refresh,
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
        mode_map,
        cmd_tx,
        pending,
        child,
        pid,
        prompt_caps,
    }))
}

#[allow(clippy::too_many_arguments)]
async fn run_connection(
    transport: impl agent_client_protocol::ConnectTo<Client> + 'static,
    cwd: PathBuf,
    mcp_servers: Vec<agent_client_protocol::v1::schema::McpServer>,
    additional_directories: Vec<PathBuf>,
    provider_name: String,
    mode_map: Option<ModeConfigMap>,
    model_style: Option<ModelConfigStyle>,
    limit_dialect: LimitDialect,
    local_offset: UtcOffset,
    model: ModelChoice,
    permission_mode: PermissionMode,
    sink: Arc<dyn EventSink>,
    pending: Arc<Mutex<HashMap<PermissionRequestId, oneshot::Sender<String>>>>,
    mut cmd_rx: mpsc::Receiver<SessionCommand>,
    ready_tx: oneshot::Sender<ProviderResult<(SessionId, PromptCapabilities)>>,
    quota_refresh: Duration,
) -> ProviderResult<()> {
    let sink_n = Arc::clone(&sink);
    let sink_q = Arc::clone(&sink);
    let sink_p = Arc::clone(&sink);
    let pending_p = Arc::clone(&pending);
    let provider_quota = provider_name.clone();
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
        .on_receive_notification(
            async move |update: QuotaStatusUpdateNotification, _cx| {
                quota::ingest(&sink_q, &provider_quota, update.pools).await;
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
                let init = cx.send_request(initialize_request()).block_task().await?;
                let prompt_caps = init.agent_capabilities.prompt_capabilities;
                let quota_supported = init.agent_capabilities.quota.is_some();
                let mut new_session = NewSessionRequest::new(cwd);
                if !mcp_servers.is_empty() {
                    new_session = new_session.mcp_servers(mcp_servers);
                }
                if !additional_directories.is_empty() {
                    new_session = new_session.additional_directories(additional_directories);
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
                    mode_map,
                    model_style,
                    &acp_session_id,
                    &model,
                    permission_mode,
                )
                .await?;
                let mut loop_ctx = SessionLoopCtx::new(
                    cx,
                    acp_session_id,
                    provider_name,
                    LimitContext {
                        dialect: limit_dialect,
                        local_offset,
                    },
                    sink,
                    pending,
                    quota_supported.then_some(quota_refresh),
                );
                loop_ctx.mode_map = mode_map;
                start_ready_loop(
                    ready_tx,
                    session_id,
                    prompt_caps,
                    loop_ctx,
                    &mut cmd_rx,
                    quota_supported,
                )
                .await?;
                Ok(())
            },
        )
        .await;
    outcome.map_err(ProviderError::from)
}

async fn start_ready_loop(
    ready_tx: oneshot::Sender<ProviderResult<(SessionId, PromptCapabilities)>>,
    session_id: SessionId,
    prompt_caps: PromptCapabilities,
    ctx: SessionLoopCtx,
    cmd_rx: &mut mpsc::Receiver<SessionCommand>,
    quota_supported: bool,
) -> Result<(), agent_client_protocol::Error> {
    if ready_tx.send(Ok((session_id, prompt_caps))).is_err() {
        return Ok(());
    }
    quota::request_if_supported(
        quota_supported,
        ctx.cx.clone(),
        Arc::clone(&ctx.sink),
        ctx.provider_name.clone(),
    );
    session_command_loop(ctx, cmd_rx).await
}

async fn apply_provider_session_config(
    cx: &agent_client_protocol::v1::ConnectionTo<Agent>,
    mode_map: Option<ModeConfigMap>,
    model_style: Option<ModelConfigStyle>,
    session_id: &agent_client_protocol::v1::schema::SessionId,
    model: &ModelChoice,
    permission_mode: PermissionMode,
) -> Result<(), agent_client_protocol::Error> {
    let Some(style) = model_style else {
        return Ok(());
    };
    let Some(permission_config) = mode_config_value(mode_map, permission_mode) else {
        return Ok(());
    };
    let model_config = style.value(&model.model);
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

/// `initialize` request advertising `session.compaction`, so agents send `compaction_update`.
pub(crate) fn initialize_request() -> InitializeRequest {
    InitializeRequest::new(ProtocolVersion::V1).client_capabilities(
        ClientCapabilities::new()
            .session(ClientSessionCapabilities::new().compaction(CompactionCapabilities::new())),
    )
}

#[cfg(test)]
mod tests {
    use super::initialize_request;

    #[test]
    fn initialize_advertises_session_compaction() {
        let value = serde_json::to_value(initialize_request()).expect("serialize");
        let compaction = &value["clientCapabilities"]["session"]["compaction"];
        assert_eq!(compaction, &serde_json::json!({}));
    }
}
