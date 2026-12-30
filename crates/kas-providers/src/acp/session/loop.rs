//! Session command actor loop and live permission-mode updates.

use super::super::config::{SessionConfig, live_model_changes, mode_config_value};
use super::super::map;
use super::super::quota;
use super::acp_error_message;
use super::handle::{APPLY_LIVE_MODE_TIMEOUT, LimitContext, SessionCommand};
use crate::limits::{ErrorPayload, event_for_error};
use agent_client_protocol::Agent;
use agent_client_protocol::v1::schema::{
    CancelNotification, PromptRequest, SetSessionConfigOptionRequest,
};
use kas_app::{AppError, AppResult, EventSink};
use kas_domain::PermissionRequestId;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use time::OffsetDateTime;
use tokio::sync::{Mutex, mpsc, oneshot};

type PromptTask = tokio::task::JoinHandle<Result<(), agent_client_protocol::Error>>;
type PendingPermissions = Arc<Mutex<HashMap<PermissionRequestId, oneshot::Sender<String>>>>;

/// State owned by the ACP session command loop.
pub(in crate::acp) struct SessionLoopCtx {
    pub(in crate::acp) cx: agent_client_protocol::v1::ConnectionTo<Agent>,
    pub(in crate::acp) acp_session_id: agent_client_protocol::v1::schema::SessionId,
    pub(in crate::acp) provider_name: String,
    pub(in crate::acp) config: SessionConfig,
    pub(in crate::acp) limit: LimitContext,
    pub(in crate::acp) sink: Arc<dyn EventSink>,
    pub(in crate::acp) pending: PendingPermissions,
    pub(in crate::acp) quota_refresh: Option<Duration>,
    /// True from sending a prompt until the agent has answered it. The turn is over once
    /// the answer is in, even while its closing events are still being emitted, so a prompt
    /// triggered by `TurnFinished` is accepted instead of bouncing as busy.
    turn_open: Arc<AtomicBool>,
}

impl SessionLoopCtx {
    pub(in crate::acp) fn new(
        cx: agent_client_protocol::v1::ConnectionTo<Agent>,
        acp_session_id: agent_client_protocol::v1::schema::SessionId,
        provider_name: String,
        limit: LimitContext,
        sink: Arc<dyn EventSink>,
        pending: PendingPermissions,
        quota_refresh: Option<Duration>,
    ) -> Self {
        Self {
            cx,
            acp_session_id,
            provider_name,
            config: SessionConfig::default(),
            limit,
            sink,
            pending,
            quota_refresh,
            turn_open: Arc::new(AtomicBool::new(false)),
        }
    }
}

enum LoopAction {
    Continue,
    Stop,
}

pub(in crate::acp) async fn session_command_loop(
    ctx: SessionLoopCtx,
    cmd_rx: &mut mpsc::Receiver<SessionCommand>,
) -> Result<(), agent_client_protocol::Error> {
    let mut prompt_task: Option<PromptTask> = None;
    let mut quota_ticker = super::refresh::refresh_ticker(ctx.quota_refresh);
    loop {
        tokio::select! {
            command = cmd_rx.recv() => {
                let Some(command) = command else {
                    break;
                };
                if matches!(
                    handle_session_command(&ctx, command, &mut prompt_task).await,
                    LoopAction::Stop
                ) {
                    break;
                }
            }
            join = wait_prompt(&mut prompt_task) => {
                prompt_task = None;
                emit_prompt_error(&ctx, join).await;
            }
            () = super::refresh::wait_refresh(&mut quota_ticker) => {
                quota::request_status(
                    ctx.cx.clone(),
                    Arc::clone(&ctx.sink),
                    ctx.provider_name.clone(),
                );
            }
        }
    }
    Ok(())
}

async fn wait_prompt(
    prompt_task: &mut Option<PromptTask>,
) -> Result<Result<(), agent_client_protocol::Error>, tokio::task::JoinError> {
    match prompt_task.as_mut() {
        Some(handle) => handle.await,
        None => std::future::pending().await,
    }
}

async fn emit_prompt_error(
    ctx: &SessionLoopCtx,
    join: Result<Result<(), agent_client_protocol::Error>, tokio::task::JoinError>,
) {
    if let Ok(Err(err)) = join {
        let now = OffsetDateTime::now_utc().to_offset(ctx.limit.local_offset);
        let message = acp_error_message(&err);
        let payload = ErrorPayload {
            message: &message,
            code: Some(i64::from(err.code.value())),
            http_status: None,
            retry_after: None,
        };
        ctx.sink
            .emit(event_for_error(ctx.limit.dialect, &payload, now))
            .await;
    }
}

async fn handle_session_command(
    ctx: &SessionLoopCtx,
    command: SessionCommand,
    prompt_task: &mut Option<PromptTask>,
) -> LoopAction {
    match command {
        SessionCommand::Prompt { blocks, reply } => {
            start_prompt(ctx, blocks, reply, prompt_task).await;
            LoopAction::Continue
        }
        SessionCommand::Cancel { reply } => {
            let result = ctx
                .cx
                .send_notification(CancelNotification::new(ctx.acp_session_id.clone()))
                .map_err(|err| AppError::Provider(err.to_string()));
            // The protocol wants the open requests of a cancelled turn answered
            // `cancelled`, after the notification: the agent may not end the turn before.
            ctx.pending.lock().await.clear();
            let _ = reply.send(result);
            LoopAction::Continue
        }
        SessionCommand::AnswerPermission {
            request,
            option_id,
            reply,
        } => {
            let result = deliver_permission_answer(&ctx.pending, request, option_id).await;
            let _ = reply.send(result);
            LoopAction::Continue
        }
        SessionCommand::SetPermissionMode { mode, reply } => {
            let changes = mode_config_value(ctx.config.mode_map, mode)
                .map(|value| ("mode", value.to_owned()))
                .into_iter()
                .collect();
            spawn_apply_live_config(ctx, "permission mode", changes);
            let _ = reply.send(Ok(()));
            LoopAction::Continue
        }
        SessionCommand::SetModel { model, reply } => {
            spawn_apply_live_config(ctx, "model", live_model_changes(ctx.config, &model));
            let _ = reply.send(Ok(()));
            LoopAction::Continue
        }
        SessionCommand::Steer { blocks, reply } => {
            let open = ctx.turn_open.load(Ordering::Acquire);
            super::steer::spawn_steer(
                ctx.cx.clone(),
                ctx.acp_session_id.clone(),
                open,
                blocks,
                reply,
            );
            LoopAction::Continue
        }
        SessionCommand::Close { reply } => {
            ctx.pending.lock().await.clear();
            if let Some(handle) = prompt_task.take() {
                handle.abort();
            }
            let _ = reply.send(Ok(()));
            LoopAction::Stop
        }
    }
}

async fn start_prompt(
    ctx: &SessionLoopCtx,
    blocks: Vec<agent_client_protocol::v1::schema::ContentBlock>,
    reply: oneshot::Sender<AppResult<()>>,
    prompt_task: &mut Option<PromptTask>,
) {
    if ctx.turn_open.load(Ordering::Acquire) {
        let _ = reply.send(Err(AppError::Busy(
            "a prompt is already in flight".to_owned(),
        )));
        return;
    }
    // The previous turn is answered; let its closing events (usage, `TurnFinished`) land
    // before the next turn can emit anything, so the two never interleave.
    if let Some(previous) = prompt_task.take() {
        emit_prompt_error(ctx, previous.await).await;
    }
    ctx.turn_open.store(true, Ordering::Release);
    let cx = ctx.cx.clone();
    let sid = ctx.acp_session_id.clone();
    let sink = Arc::clone(&ctx.sink);
    let turn_open = Arc::clone(&ctx.turn_open);
    let handle = tokio::spawn(async move {
        let response = cx
            .send_request(PromptRequest::new(sid, blocks))
            .block_task()
            .await;
        turn_open.store(false, Ordering::Release);
        let response = response?;
        if let Some(usage) = response.usage.as_ref() {
            sink.emit(kas_domain::AgentEventKind::Usage {
                usage: map::map_prompt_usage(usage),
            })
            .await;
        } else {
            log_missing_usage(&response);
        }
        sink.emit(kas_domain::AgentEventKind::TurnFinished {
            stop_reason: map::map_stop_reason(response.stop_reason),
        })
        .await;
        Ok(())
    });
    *prompt_task = Some(handle);
    let _ = reply.send(Ok(()));
}

/// Notes, at debug level, which fields a prompt response carried when it had no `usage`.
/// Only the names are logged, never the values, so a live run shows where a provider
/// that does not use the standard field reports its token counts.
fn log_missing_usage(response: &agent_client_protocol::v1::schema::PromptResponse) {
    let fields = serde_json::to_value(response)
        .ok()
        .and_then(|value| match value {
            serde_json::Value::Object(map) => Some(map.keys().cloned().collect::<Vec<_>>()),
            _ => None,
        })
        .unwrap_or_default();
    tracing::debug!(?fields, "ACP session/prompt response carried no usage");
}

async fn deliver_permission_answer(
    pending: &Mutex<HashMap<PermissionRequestId, oneshot::Sender<String>>>,
    request: PermissionRequestId,
    option_id: String,
) -> AppResult<()> {
    match pending.lock().await.remove(&request) {
        Some(tx) => {
            if tx.send(option_id).is_err() {
                Err(AppError::Provider("permission waiter dropped".to_owned()))
            } else {
                Ok(())
            }
        }
        None => Err(AppError::NotFound {
            entity: "permission_request",
            id: request.to_string(),
        }),
    }
}

/// Spawns a bounded live `session/set_config_option` update so the session actor never awaits
/// the provider inline; `what` names the setting in logs.
fn spawn_apply_live_config(
    ctx: &SessionLoopCtx,
    what: &'static str,
    changes: Vec<(&'static str, String)>,
) {
    if changes.is_empty() {
        return;
    }
    let cx = ctx.cx.clone();
    let session_id = ctx.acp_session_id.clone();
    tokio::spawn(async move {
        match tokio::time::timeout(
            APPLY_LIVE_MODE_TIMEOUT,
            apply_live_config(&cx, &session_id, changes),
        )
        .await
        {
            Ok(Ok(())) => {}
            Ok(Err(err)) => {
                tracing::warn!(error = %err, "ACP session/set_config_option for {what} failed");
            }
            Err(_) => {
                tracing::warn!("ACP session/set_config_option for {what} timed out");
            }
        }
    });
}

async fn apply_live_config(
    cx: &agent_client_protocol::v1::ConnectionTo<Agent>,
    session_id: &agent_client_protocol::v1::schema::SessionId,
    changes: Vec<(&'static str, String)>,
) -> AppResult<()> {
    for (config_id, value) in changes {
        cx.send_request(SetSessionConfigOptionRequest::new(
            session_id.clone(),
            config_id,
            value.as_str(),
        ))
        .block_task()
        .await
        .map_err(|err| AppError::Provider(err.to_string()))?;
    }
    Ok(())
}
