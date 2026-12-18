//! Live ACP session handle and its command loop.

use super::config::mode_config_value;
use super::map;
use crate::limits::{ErrorPayload, LimitDialect, event_for_error};

/// Limit classification knobs threaded from the registry into the session loop.
#[derive(Debug, Clone, Copy)]
pub(super) struct LimitContext {
    pub(super) dialect: LimitDialect,
    pub(super) local_offset: UtcOffset,
}
use agent_client_protocol::Agent;
use agent_client_protocol::v1::schema::{
    CancelNotification, ContentBlock, PromptRequest, SetSessionConfigOptionRequest, TextContent,
};
use kas_app::{AgentSession, AppError, AppResult, EventSink, PromptInput};
use kas_domain::{PermissionMode, PermissionRequestId, SessionId};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use time::{OffsetDateTime, UtcOffset};
use tokio::process::Child;
use tokio::sync::{Mutex, mpsc, oneshot};

/// Bound for ACP `session/set_config_option` when applying a live permission mode.
///
/// The session actor must not await this inline: the provider may already be blocked on a
/// permission answer and will never confirm the config change, which would deadlock the loop.
const APPLY_LIVE_MODE_TIMEOUT: Duration = Duration::from_secs(5);

/// Commands sent from [`AcpSession`] into the connection task.
pub(super) enum SessionCommand {
    Prompt {
        text: String,
        reply: oneshot::Sender<AppResult<()>>,
    },
    Cancel {
        reply: oneshot::Sender<AppResult<()>>,
    },
    AnswerPermission {
        request: PermissionRequestId,
        option_id: String,
        reply: oneshot::Sender<AppResult<()>>,
    },
    SetPermissionMode {
        mode: PermissionMode,
        reply: oneshot::Sender<AppResult<()>>,
    },
    Close {
        reply: oneshot::Sender<AppResult<()>>,
    },
}

pub(super) struct AcpSession {
    pub(super) session_id: SessionId,
    pub(super) provider_name: String,
    pub(super) cmd_tx: mpsc::Sender<SessionCommand>,
    pub(super) pending: Arc<Mutex<HashMap<PermissionRequestId, oneshot::Sender<String>>>>,
    pub(super) child: Arc<Mutex<Option<Child>>>,
}

impl AcpSession {
    async fn call(
        &self,
        kind: &str,
        build: impl FnOnce(oneshot::Sender<AppResult<()>>) -> SessionCommand,
    ) -> AppResult<()> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.cmd_tx
            .send(build(reply_tx))
            .await
            .map_err(|_| AppError::Provider("ACP session closed".to_owned()))?;
        reply_rx
            .await
            .map_err(|_| AppError::Provider(format!("ACP session dropped {kind} reply")))?
    }
}

#[async_trait::async_trait]
impl AgentSession for AcpSession {
    fn session_id(&self) -> SessionId {
        self.session_id.clone()
    }

    async fn prompt(&self, input: PromptInput) -> AppResult<()> {
        self.call("prompt", |reply| SessionCommand::Prompt {
            text: input.text,
            reply,
        })
        .await
    }

    async fn cancel(&self) -> AppResult<()> {
        self.call("cancel", |reply| SessionCommand::Cancel { reply })
            .await
    }

    async fn answer_permission(
        &self,
        request: PermissionRequestId,
        option_id: &str,
    ) -> AppResult<()> {
        self.call("permission", |reply| SessionCommand::AnswerPermission {
            request,
            option_id: option_id.to_owned(),
            reply,
        })
        .await
    }

    async fn close(&self) -> AppResult<()> {
        let (reply_tx, reply_rx) = oneshot::channel();
        let _ = self
            .cmd_tx
            .send(SessionCommand::Close { reply: reply_tx })
            .await;
        let _ = reply_rx.await;
        let mut guard = self.child.lock().await;
        if let Some(mut child) = guard.take() {
            let _ = child.kill().await;
        }
        let mut pending = self.pending.lock().await;
        pending.clear();
        Ok(())
    }

    async fn set_permission_mode(&self, mode: PermissionMode) -> AppResult<()> {
        // Providers without a mode mapping are a no-op: app-level policy still reads the stored mode.
        if mode_config_value(&self.provider_name, mode).is_none() {
            return Ok(());
        }
        self.call("set_permission_mode", |reply| {
            SessionCommand::SetPermissionMode { mode, reply }
        })
        .await
    }
}

pub(super) async fn session_command_loop(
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

/// Combines JSON-RPC message and optional data text for limit classification.
pub(crate) fn acp_error_message(err: &agent_client_protocol::Error) -> String {
    match &err.data {
        Some(serde_json::Value::String(data)) if !data.is_empty() => {
            format!("{} {data}", err.message)
        }
        Some(data) => format!("{} {data}", err.message),
        None => err.message.clone(),
    }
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
