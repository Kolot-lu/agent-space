//! Controllable live session used by service tests.

use crate::ports::{AgentSession, EventSink, PermissionPrompt, SteerOutcome};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::{PermissionMode, SessionId};
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;

/// Records prompts, cancels, permission answers and closes for one fake session.
#[derive(Clone, Default)]
pub struct FakeSessionRecord {
    /// Texts passed to [`AgentSession::prompt`].
    pub prompts: Vec<String>,
    /// Full prompt inputs passed to [`AgentSession::prompt`], including attachments.
    pub prompt_inputs: Vec<crate::ports::PromptInput>,
    /// How many times [`AgentSession::cancel`] was called.
    pub cancels: u32,
    /// `(request_id, option_id)` pairs from [`AgentSession::answer_permission`].
    pub answers: Vec<(kas_domain::PermissionRequestId, String)>,
    /// Modes passed to [`AgentSession::set_permission_mode`].
    pub permission_modes: Vec<PermissionMode>,
    /// Choices passed to [`AgentSession::set_model`].
    pub models: Vec<kas_domain::ModelChoice>,
    /// Whether [`AgentSession::close`] was called.
    pub closed: bool,
    /// Texts passed to [`AgentSession::steer`] that the fake reported as injected.
    pub steers: Vec<String>,
}

/// Controllable live session that forwards timeline events through the sink from `start`.
pub struct FakeSession {
    pub(super) id: SessionId,
    pub(super) sink: Arc<dyn EventSink>,
    pub(super) record: Mutex<FakeSessionRecord>,
    pub(super) pid: Mutex<Option<u32>>,
    pub(super) fail_next_prompt: Mutex<bool>,
    pub(super) fail_next_cancel: Mutex<bool>,
    pub(super) fail_next_answer: Mutex<bool>,
    pub(super) held_prompt: Mutex<Option<Arc<Notify>>>,
    pub(super) fail_next_set_permission_mode: Mutex<bool>,
    pub(super) delay_next_set_permission_mode: Mutex<Option<std::time::Duration>>,
    pub(super) fail_next_set_model: Mutex<bool>,
    pub(super) hang_close: Mutex<bool>,
    /// The turn stays open after a cancel until the test ends it, like a provider that
    /// answers late.
    pub(super) hold_cancelled_turn: Mutex<bool>,
    /// `Some`: the session steers and [`AgentSession::steer`] answers with this outcome.
    pub(super) steering: Mutex<Option<SteerOutcome>>,
}

impl FakeSession {
    /// Makes [`AgentSession::close`] never return, like a provider that does not answer.
    pub fn hang_close(&self) {
        *lock(&self.hang_close) = true;
    }

    /// Makes [`AgentSession::cancel`] return without ending the turn; the test ends it
    /// with [`Self::emit_cancelled_turn`], or never does.
    pub fn hold_cancelled_turn(&self) {
        *lock(&self.hold_cancelled_turn) = true;
    }

    /// Ends the turn as cancelled.
    pub async fn emit_cancelled_turn(&self) {
        use kas_domain::{AgentEventKind, StopReason};
        self.emit(AgentEventKind::TurnFinished {
            stop_reason: StopReason::Cancelled,
        })
        .await;
    }

    /// Snapshot of recorded session calls.
    #[must_use]
    pub fn record(&self) -> FakeSessionRecord {
        lock(&self.record).clone()
    }

    /// Sets the pid [`AgentSession::process_id`] reports (`None` by default).
    pub fn set_process_id(&self, pid: Option<u32>) {
        *lock(&self.pid) = pid;
    }

    /// Makes the next [`AgentSession::prompt`] call fail with the same error
    /// `kas-providers::acp` returns when a turn is already running, to exercise callers' race
    /// fallbacks (for example [`crate::CoordinatorService::send`]).
    pub fn fail_next_prompt(&self) {
        *lock(&self.fail_next_prompt) = true;
    }

    /// Makes the next [`AgentSession::prompt`] call return only once the returned handle is
    /// notified, like a provider that takes its time to accept it.
    #[must_use]
    pub fn hold_next_prompt(&self) -> Arc<Notify> {
        let release = Arc::new(Notify::new());
        *lock(&self.held_prompt) = Some(Arc::clone(&release));
        release
    }

    /// Makes the next [`AgentSession::cancel`] call fail once (for `pause_all` failure paths).
    pub fn fail_next_cancel(&self) {
        *lock(&self.fail_next_cancel) = true;
    }

    /// Makes the next [`AgentSession::answer_permission`] call fail like a session that no
    /// longer knows the request.
    pub fn forget_next_request(&self) {
        *lock(&self.fail_next_answer) = true;
    }

    /// Makes the next [`AgentSession::set_permission_mode`] call fail with a provider error.
    pub fn fail_next_set_permission_mode(&self) {
        *lock(&self.fail_next_set_permission_mode) = true;
    }

    /// Makes the next [`AgentSession::set_model`] call fail as "cannot switch live".
    pub fn fail_next_set_model(&self) {
        *lock(&self.fail_next_set_model) = true;
    }

    /// Makes the next [`AgentSession::set_permission_mode`] call sleep for `delay` before returning.
    pub fn delay_next_set_permission_mode(&self, delay: std::time::Duration) {
        *lock(&self.delay_next_set_permission_mode) = Some(delay);
    }

    /// Makes the session report steering support and answer [`AgentSession::steer`] with
    /// `outcome` (`None` turns steering off again).
    pub fn set_steering(&self, outcome: Option<SteerOutcome>) {
        *lock(&self.steering) = outcome;
    }

    /// Emits an arbitrary timeline event through the session sink.
    pub async fn emit(&self, kind: kas_domain::AgentEventKind) {
        self.sink.emit(kind).await;
    }

    /// Emits [`kas_domain::AgentEventKind::TurnFinished`] through the session sink.
    pub async fn emit_turn_finished(&self) {
        use kas_domain::{AgentEventKind, StopReason};
        self.emit(AgentEventKind::TurnFinished {
            stop_reason: StopReason::EndTurn,
        })
        .await;
    }

    /// Raises a permission prompt through the session sink under a fresh id and returns that id.
    ///
    /// # Errors
    /// Returns the sink's error when it could not record the request.
    pub async fn request_permission(
        &self,
        prompt: PermissionPrompt,
    ) -> AppResult<kas_domain::PermissionRequestId> {
        let id = kas_domain::PermissionRequestId::from_uuid(uuid::Uuid::now_v7());
        self.sink.request_permission(id, prompt).await?;
        Ok(id)
    }
}

#[async_trait::async_trait]
impl AgentSession for FakeSession {
    fn session_id(&self) -> SessionId {
        self.id.clone()
    }

    fn process_id(&self) -> Option<u32> {
        *lock(&self.pid)
    }

    async fn prompt(&self, input: crate::ports::PromptInput) -> AppResult<()> {
        if std::mem::take(&mut *lock(&self.fail_next_prompt)) {
            return Err(AppError::Busy("a prompt is already in flight".to_owned()));
        }
        {
            let mut record = lock(&self.record);
            record.prompts.push(input.text.clone());
            record.prompt_inputs.push(input);
        }
        let held = lock(&self.held_prompt).take();
        if let Some(release) = held {
            release.notified().await;
        }
        Ok(())
    }

    async fn cancel(&self) -> AppResult<()> {
        {
            let mut fail = lock(&self.fail_next_cancel);
            if *fail {
                *fail = false;
                return Err(AppError::Provider(
                    "fake session rejected cancel".to_owned(),
                ));
            }
        }
        {
            let mut record = lock(&self.record);
            record.cancels = record.cancels.saturating_add(1);
        }
        let held = *lock(&self.hold_cancelled_turn);
        if !held {
            self.emit_cancelled_turn().await;
        }
        Ok(())
    }

    async fn answer_permission(
        &self,
        request: kas_domain::PermissionRequestId,
        option_id: &str,
    ) -> AppResult<()> {
        if std::mem::take(&mut *lock(&self.fail_next_answer)) {
            return Err(AppError::NotFound {
                entity: "permission_request",
                id: request.to_string(),
            });
        }
        lock(&self.record)
            .answers
            .push((request, option_id.to_owned()));
        Ok(())
    }

    async fn close(&self) -> AppResult<()> {
        lock(&self.record).closed = true;
        let hang = *lock(&self.hang_close);
        if hang {
            std::future::pending::<()>().await;
        }
        Ok(())
    }

    async fn set_permission_mode(&self, mode: PermissionMode) -> AppResult<()> {
        {
            let mut fail = lock(&self.fail_next_set_permission_mode);
            if *fail {
                *fail = false;
                return Err(AppError::Provider(
                    "fake session rejected permission mode change".to_owned(),
                ));
            }
        }
        let delay = lock(&self.delay_next_set_permission_mode).take();
        if let Some(delay) = delay {
            tokio::time::sleep(delay).await;
        }
        lock(&self.record).permission_modes.push(mode);
        Ok(())
    }

    async fn set_model(&self, model: &kas_domain::ModelChoice) -> AppResult<()> {
        {
            let mut fail = lock(&self.fail_next_set_model);
            if *fail {
                *fail = false;
                return Err(AppError::Validation(
                    "this provider cannot switch models live".to_owned(),
                ));
            }
        }
        lock(&self.record).models.push(model.clone());
        Ok(())
    }

    fn supports_steering(&self) -> bool {
        lock(&self.steering).is_some()
    }

    async fn steer(&self, input: crate::ports::PromptInput) -> AppResult<SteerOutcome> {
        let outcome = (*lock(&self.steering)).unwrap_or(SteerOutcome::Unsupported);
        if outcome == SteerOutcome::Injected {
            lock(&self.record).steers.push(input.text);
        }
        Ok(outcome)
    }
}
