//! ACP session handle implementing [`AgentSession`].

use super::super::config::{SessionConfig, mode_config_value};
use crate::limits::LimitDialect;
use agent_client_protocol::v1::schema::{ContentBlock, PromptCapabilities};
use kas_app::{
    AgentSession, AppError, AppResult, PipedProcess, PromptInput, RunningProcess, SteerOutcome,
};
use kas_domain::{ModelChoice, PermissionMode, PermissionRequestId, SessionId};
use std::{collections::HashMap, sync::Arc, time::Duration};
use time::UtcOffset;
use tokio::sync::{Mutex, mpsc, oneshot};

/// Limit classification knobs threaded from the registry into the session loop.
#[derive(Debug, Clone, Copy)]
pub(in crate::acp) struct LimitContext {
    pub(in crate::acp) dialect: LimitDialect,
    pub(in crate::acp) local_offset: UtcOffset,
}

/// Bound for ACP `session/set_config_option` when applying a live permission mode or model.
///
/// The session actor must not await this inline: the provider may already be blocked on a
/// permission answer and will never confirm the config change, which would deadlock the loop.
pub(super) const APPLY_LIVE_MODE_TIMEOUT: Duration = Duration::from_secs(5);

/// Commands sent from [`AcpSession`] into the connection task.
pub(in crate::acp) enum SessionCommand {
    Prompt {
        blocks: Vec<ContentBlock>,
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
    SetModel {
        model: ModelChoice,
        reply: oneshot::Sender<AppResult<()>>,
    },
    Steer {
        blocks: Vec<ContentBlock>,
        reply: oneshot::Sender<AppResult<SteerOutcome>>,
    },
    Close {
        reply: oneshot::Sender<AppResult<()>>,
    },
}

/// Kills the provider process tree and reaps the root; errors are ignored (best effort).
pub(in crate::acp) async fn stop_process(process: &dyn PipedProcess) {
    let _ = process.kill_tree().await;
    let _ = process.wait().await;
}

pub(in crate::acp) struct AcpSession {
    pub(in crate::acp) session_id: SessionId,
    /// ACP mode / model / effort mappings from the provider profile.
    pub(in crate::acp) config: SessionConfig,
    pub(in crate::acp) cmd_tx: mpsc::Sender<SessionCommand>,
    pub(in crate::acp) pending: Arc<Mutex<HashMap<PermissionRequestId, oneshot::Sender<String>>>>,
    /// The provider process; `close` kills its whole tree.
    pub(in crate::acp) process: Arc<dyn PipedProcess>,
    /// Prompt capabilities advertised by the agent at `initialize`.
    pub(in crate::acp) prompt_caps: PromptCapabilities,
    /// Whether `_session/steering` may be used.
    pub(in crate::acp) steering: super::SteeringFlag,
}

impl AcpSession {
    async fn blocks(&self, input: &PromptInput) -> Vec<ContentBlock> {
        crate::attachments::prompt_blocks(
            &input.text,
            &input.attachments,
            &self.prompt_caps,
            input.redactor.as_deref(),
        )
        .await
    }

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

    fn process_id(&self) -> Option<u32> {
        self.process.pid()
    }

    async fn prompt(&self, input: PromptInput) -> AppResult<()> {
        let blocks = self.blocks(&input).await;
        self.call("prompt", |reply| SessionCommand::Prompt { blocks, reply })
            .await
    }

    fn supports_steering(&self) -> bool {
        self.steering.is_on()
    }

    async fn steer(&self, input: PromptInput) -> AppResult<SteerOutcome> {
        if !self.steering.is_on() {
            return Ok(SteerOutcome::Unsupported);
        }
        let blocks = self.blocks(&input).await;
        let (reply, answer) = oneshot::channel();
        self.cmd_tx
            .send(SessionCommand::Steer { blocks, reply })
            .await
            .map_err(|_| AppError::Provider("ACP session closed".to_owned()))?;
        let outcome = answer
            .await
            .map_err(|_| AppError::Provider("ACP session dropped steer reply".to_owned()))??;
        if outcome == SteerOutcome::Unsupported {
            self.steering.turn_off();
        }
        Ok(outcome)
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
        stop_process(self.process.as_ref()).await;
        let mut pending = self.pending.lock().await;
        pending.clear();
        Ok(())
    }

    async fn set_permission_mode(&self, mode: PermissionMode) -> AppResult<()> {
        // Providers without a mode mapping are a no-op: app-level policy still reads the stored mode.
        if mode_config_value(self.config.mode_map, mode).is_none() {
            return Ok(());
        }
        self.call("set_permission_mode", |reply| {
            SessionCommand::SetPermissionMode { mode, reply }
        })
        .await
    }

    async fn set_model(&self, model: &ModelChoice) -> AppResult<()> {
        if self.config.model_style.is_none() {
            return Err(AppError::Validation(
                "this provider cannot switch models live".to_owned(),
            ));
        }
        let model = model.clone();
        self.call("set_model", |reply| SessionCommand::SetModel {
            model,
            reply,
        })
        .await
    }
}
