//! Spawn an ACP child and run the connection until the session is ready.

use super::config::{SessionConfig, apply_provider_session_config};
use super::env_guard::{SessionEnvGuard, refuse_read};
use super::load::{self, OpenTarget, ReplayGate};
use super::map;
use super::mcp_calls::McpCalls;
use super::permission::handle_permission_request;
use super::quota;
use super::ready::{Ready, ReadySlot};
use super::session::{
    AcpSession, LimitContext, SessionCommand, SessionLoopCtx, SteeringFlag, session_command_loop,
    stop_process,
};
use super::spawn::{SpawnPlan, spawn_provider};
use super::stdio;
use crate::cli::Caller;
use crate::error::{ProviderError, ProviderResult};
use crate::registry::ProviderRegistry;
use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::v1::schema::{
    ClientCapabilities, ClientSessionCapabilities, CompactionCapabilities, InitializeRequest,
    PromptCapabilities, QuotaStatusUpdateNotification, ReadTextFileRequest,
    RequestPermissionRequest, SessionNotification, SessionUpdate,
};
use agent_client_protocol::{Agent, Client};
use kas_app::{AgentSession, EventSink, LaunchSpec};
use kas_domain::{EnvReadPolicy, ModelChoice, PermissionMode, PermissionRequestId, SessionId};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, mpsc, oneshot};

pub(super) async fn start_session(
    registry: &ProviderRegistry,
    spec: LaunchSpec,
    sink: Arc<dyn EventSink>,
    quota_refresh: Duration,
) -> ProviderResult<Arc<dyn AgentSession>> {
    let (plan, provider_name, limit_dialect) = SpawnPlan::from_launch(registry, &spec)?;
    let profile = registry.get(&spec.model.provider)?;
    let session_config = SessionConfig::from_profile(profile);
    let additional_directories = crate::profile::session_additional_directories(
        profile,
        &[spec.extra_dirs.as_slice(), spec.read_dirs.as_slice()].concat(),
    );
    let env_guard = SessionEnvGuard::new(profile.capabilities().env_deny(), &spec);
    let local_offset = registry.local_offset();
    let mcp_calls = McpCalls::new(profile.capabilities().announces_mcp_calls());
    let process = spawn_provider(
        registry.spawner().as_ref(),
        &plan,
        &spec.model.provider,
        Caller::Session,
    )
    .await?;
    let transport = stdio::process_lines(&process);
    let (ready_tx, ready_rx) = oneshot::channel::<Ready>();
    let ready_slot = ReadySlot::new(ready_tx);
    let (cmd_tx, cmd_rx) = mpsc::channel::<SessionCommand>(32);
    let pending = Arc::new(Mutex::new(HashMap::<
        PermissionRequestId,
        oneshot::Sender<String>,
    >::new()));
    let pending_for_handlers = Arc::clone(&pending);
    let sink_for_handlers = Arc::clone(&sink);
    let SessionEnvGuard { meta, policy } = env_guard;
    let target = OpenTarget {
        cwd: spec.cwd.clone(),
        mcp_servers: super::mcp::session_mcp_servers(&spec),
        additional_directories,
        meta,
    };
    let resume = spec.resume_session.clone();
    let resuming = resume.is_some();
    let gate = ReplayGate::default();
    let model = spec.model.clone();
    let permission_mode = spec.permission_mode;
    let process_for_task = Arc::clone(&process);
    let provider_for_task = provider_name.clone();
    let steering = SteeringFlag::new(profile.supports_steering());
    let steering_for_task = steering.clone();
    let ready_for_task = ready_slot.clone();
    tokio::spawn(async move {
        let run = run_connection(
            transport,
            target,
            policy,
            resume,
            gate,
            provider_for_task,
            session_config,
            LimitContext {
                dialect: limit_dialect,
                local_offset,
            },
            model,
            permission_mode,
            sink_for_handlers,
            pending_for_handlers,
            cmd_rx,
            ready_slot,
            quota_refresh,
            steering_for_task,
            mcp_calls,
        )
        .await;
        if let Err(err) = run {
            // Before ready, the caller learns why; after, nobody waits and this does nothing.
            ready_for_task.send(Err(err));
            stop_process(process_for_task.as_ref()).await;
        }
    });
    let ready = ready_rx
        .await
        .map_err(|_| ProviderError::provider("ACP connection task ended before ready"))
        .and_then(|result| result);
    let (session_id, prompt_caps) = match ready {
        Ok(ready) => ready,
        Err(err) => {
            // The caller falls back to a fresh session: nothing of this tree may survive.
            stop_process(process.as_ref()).await;
            return Err(if resuming {
                load::into_failed(err)
            } else {
                err
            });
        }
    };
    Ok(Arc::new(AcpSession {
        session_id,
        config: session_config,
        cmd_tx,
        pending,
        process,
        prompt_caps,
        steering,
    }))
}

#[allow(clippy::too_many_arguments)]
async fn run_connection(
    transport: impl agent_client_protocol::ConnectTo<Client> + 'static,
    target: OpenTarget,
    policy: Arc<EnvReadPolicy>,
    resume: Option<SessionId>,
    gate: ReplayGate,
    provider_name: String,
    session_config: SessionConfig,
    limits: LimitContext,
    model: ModelChoice,
    permission_mode: PermissionMode,
    sink: Arc<dyn EventSink>,
    pending: Arc<Mutex<HashMap<PermissionRequestId, oneshot::Sender<String>>>>,
    mut cmd_rx: mpsc::Receiver<SessionCommand>,
    ready_tx: ReadySlot,
    quota_refresh: Duration,
    steering: SteeringFlag,
    mcp_calls: McpCalls,
) -> ProviderResult<()> {
    let resuming = resume.is_some();
    let sink_n = Arc::clone(&sink);
    let gate_n = gate.clone();
    let sink_q = Arc::clone(&sink);
    let sink_p = Arc::clone(&sink);
    let pending_p = Arc::clone(&pending);
    let policy_p = Arc::clone(&policy);
    let provider_quota = provider_name.clone();
    let calls_n = mcp_calls.clone();
    let outcome = Client
        .v1()
        .name("kas")
        .on_receive_notification(
            async move |notification: SessionNotification, _cx| {
                if !gate_n.is_replaying() {
                    forward_update(&sink_n, &calls_n, notification.update).await;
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
                handle_permission_request(
                    request, responder, &sink_p, &pending_p, &policy_p, &mcp_calls,
                )
                .await
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: ReadTextFileRequest, responder, _cx| {
                responder.respond_with_result(refuse_read(&request, &policy))
            },
            agent_client_protocol::on_receive_request!(),
        )
        .connect_with(
            transport,
            |cx: agent_client_protocol::v1::ConnectionTo<Agent>| async move {
                let init = cx.send_request(initialize_request()).block_task().await?;
                steering.record(init.meta.as_ref());
                let prompt_caps = init.agent_capabilities.prompt_capabilities;
                let quota_supported = init.agent_capabilities.quota.is_some();
                let agent_supports_load = init.agent_capabilities.load_session;
                let opened = load::open_session(&cx, resume, target, agent_supports_load, &gate);
                let (session_id, acp_session_id) = match opened.await {
                    Ok(opened) => opened,
                    Err(err) => {
                        let message = err.to_string();
                        let _ = ready_tx.send(Err(err));
                        return Err(internal_error(message));
                    }
                };
                if let Err(err) = apply_provider_session_config(
                    &cx,
                    session_config,
                    &acp_session_id,
                    &model,
                    permission_mode,
                )
                .await
                {
                    if resuming {
                        let _ = ready_tx.send(Err(load::failed(&err)));
                    }
                    return Err(err);
                }
                let mut loop_ctx = SessionLoopCtx::new(
                    cx,
                    acp_session_id,
                    provider_name,
                    limits,
                    sink,
                    pending,
                    quota_supported.then_some(quota_refresh),
                );
                loop_ctx.config = session_config;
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

async fn forward_update(sink: &Arc<dyn EventSink>, calls: &McpCalls, update: SessionUpdate) {
    calls.note(&update);
    for kind in map::map_session_update(update) {
        sink.emit(kind).await;
    }
}

fn internal_error(message: String) -> agent_client_protocol::Error {
    agent_client_protocol::Error::new(agent_client_protocol::ErrorCode::INTERNAL_ERROR, message)
}

async fn start_ready_loop(
    ready_tx: ReadySlot,
    session_id: SessionId,
    prompt_caps: PromptCapabilities,
    ctx: SessionLoopCtx,
    cmd_rx: &mut mpsc::Receiver<SessionCommand>,
    quota_supported: bool,
) -> Result<(), agent_client_protocol::Error> {
    if !ready_tx.send(Ok((session_id, prompt_caps))) {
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
