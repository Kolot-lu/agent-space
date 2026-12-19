//! Session command actor loop and live permission-mode updates.

use super::super::config::mode_config_value;
use super::super::map;
use super::acp_error_message;
use super::handle::{APPLY_LIVE_MODE_TIMEOUT, LimitContext, SessionCommand};
use crate::limits::{ErrorPayload, event_for_error};
use agent_client_protocol::Agent;
use agent_client_protocol::v1::schema::{
    CancelNotification, ContentBlock, PromptRequest, SetSessionConfigOptionRequest, TextContent,
};
use kas_app::{AppError, AppResult, EventSink};
use kas_domain::{PermissionMode, PermissionRequestId};
use std::collections::HashMap;
use std::sync::Arc;
use time::OffsetDateTime;
use tokio::sync::{Mutex, mpsc, oneshot};

pub(in crate::acp) async fn session_command_loop(
    cx: agent_client_protocol::v1::ConnectionTo<Agent>,
    acp_session_id: agent_client_protocol::v1::schema::SessionId,
    provider_name: String,
    limit: LimitContext,
    sink: Arc<dyn EventSink>,
    pending: Arc<Mutex<HashMap<PermissionRequestId, oneshot::Sender<String>>>>,
    cmd_rx: &mut mpsc::Receiver<SessionCommand>,
) -> Result<(), agent_client_protocol::Error> {
    let mut prompt_task: Option<tokio::task::JoinHandle<Result<(), agent_client_protocol::Error>>> =
        None;
    loop {
        tokio::select! {
            command = cmd_rx.recv() => {
                let Some(command) = command else {
                    break;
                };
                match command {
                    SessionCommand::Prompt { text, reply } => {
                        if prompt_task.is_some() {
                            let _ = reply.send(Err(AppError::Busy(
                                "a prompt is already in flight".to_owned(),
                            )));
                            continue;
                        }
                        let cx2 = cx.clone();
                        let sid = acp_session_id.clone();
                        let sink2 = Arc::clone(&sink);
                        let handle = tokio::spawn(async move {
                            let response = cx2
                                .send_request(PromptRequest::new(
                                    sid,
                                    vec![ContentBlock::Text(TextContent::new(text))],
                                ))
                                .block_task()
                                .await?;
                            sink2
                                .emit(kas_domain::AgentEventKind::TurnFinished {
                                    stop_reason: map::map_stop_reason(response.stop_reason),
                                })
                                .await;
                            Ok(())
                        });
                        prompt_task = Some(handle);
                        let _ = reply.send(Ok(()));
                    }
                    SessionCommand::Cancel { reply } => {
                        let result = cx
                            .send_notification(CancelNotification::new(acp_session_id.clone()))
                            .map_err(|err| AppError::Provider(err.to_string()));
                        let _ = reply.send(result);
                    }
                    SessionCommand::AnswerPermission {
                        request,
                        option_id,
                        reply,
                    } => {
                        let result = deliver_permission_answer(&pending, request, option_id).await;
                        let _ = reply.send(result);
                    }
                    SessionCommand::SetPermissionMode { mode, reply } => {
                        spawn_apply_live_mode(
                            cx.clone(),
                            acp_session_id.clone(),
                            provider_name.clone(),
                            mode,
                        );
                        let _ = reply.send(Ok(()));
                    }
                    SessionCommand::Close { reply } => {
                        for (_, tx) in pending.lock().await.drain() {
                            let _ = tx.send(String::new());
                        }
                        if let Some(handle) = prompt_task.take() {
                            handle.abort();
                        }
                        let _ = reply.send(Ok(()));
                        break;
                    }
                }
            }
            join = async {
                match prompt_task.as_mut() {
                    Some(handle) => handle.await,
                    None => std::future::pending().await,
                }
            } => {
                prompt_task = None;
                if let Ok(Err(err)) = join {
                    let now = OffsetDateTime::now_utc().to_offset(limit.local_offset);
                    let message = acp_error_message(&err);
                    let payload = ErrorPayload {
                        message: &message,
                        code: Some(i64::from(err.code.value())),
                        http_status: None,
                        retry_after: None,
                    };
                    sink.emit(event_for_error(limit.dialect, &payload, now))
                        .await;
                }
            }
        }
    }
    Ok(())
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

/// Spawns a bounded live-mode update so the session actor never awaits the provider inline.
fn spawn_apply_live_mode(
    cx: agent_client_protocol::v1::ConnectionTo<Agent>,
    session_id: agent_client_protocol::v1::schema::SessionId,
    provider_name: String,
    mode: PermissionMode,
) {
    tokio::spawn(async move {
        match tokio::time::timeout(
            APPLY_LIVE_MODE_TIMEOUT,
            apply_live_mode(&cx, &session_id, &provider_name, mode),
        )
        .await
        {
            Ok(Ok(())) => {}
            Ok(Err(err)) => {
                tracing::warn!(
                    error = %err,
                    "ACP session/set_config_option for permission mode failed"
                );
            }
            Err(_) => {
                tracing::warn!("ACP session/set_config_option for permission mode timed out");
            }
        }
    });
}

async fn apply_live_mode(
    cx: &agent_client_protocol::v1::ConnectionTo<Agent>,
    session_id: &agent_client_protocol::v1::schema::SessionId,
    provider_name: &str,
    mode: PermissionMode,
) -> AppResult<()> {
    let Some(value) = mode_config_value(provider_name, mode) else {
        return Ok(());
    };
    cx.send_request(SetSessionConfigOptionRequest::new(
        session_id.clone(),
        "mode",
        value,
    ))
    .block_task()
    .await
    .map(|_| ())
    .map_err(|err| AppError::Provider(err.to_string()))
}
