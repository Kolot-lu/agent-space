//! Live ACP session handle and its command loop.

use super::map;
use agent_client_protocol::Agent;
use agent_client_protocol::v1::schema::{
    CancelNotification, ContentBlock, PromptRequest, TextContent,
};
use as_app::{AgentSession, AppError, AppResult, EventSink, PromptInput};
use as_domain::{AgentEventKind, PermissionRequestId, SessionId};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::process::Child;
use tokio::sync::{Mutex, mpsc, oneshot};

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
    Close {
        reply: oneshot::Sender<AppResult<()>>,
    },
}

pub(super) struct AcpSession {
    pub(super) session_id: SessionId,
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
}

pub(super) async fn session_command_loop(
    cx: agent_client_protocol::v1::ConnectionTo<Agent>,
    acp_session_id: agent_client_protocol::v1::schema::SessionId,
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
                            let _ = reply.send(Err(AppError::Provider(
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
                                .emit(AgentEventKind::TurnFinished {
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
                        let sender = pending.lock().await.remove(&request);
                        let result = match sender {
                            Some(tx) => {
                                if tx.send(option_id).is_err() {
                                    Err(AppError::Provider(
                                        "permission waiter dropped".to_owned(),
                                    ))
                                } else {
                                    Ok(())
                                }
                            }
                            None => Err(AppError::NotFound {
                                entity: "permission_request",
                                id: request.to_string(),
                            }),
                        };
                        let _ = reply.send(result);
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
                    sink.emit(AgentEventKind::Error {
                        message: err.to_string(),
                    })
                    .await;
                }
            }
        }
    }
    Ok(())
}
