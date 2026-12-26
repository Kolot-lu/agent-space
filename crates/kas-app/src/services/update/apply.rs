//! Apply: drain, backup, state record, swap, restart; and cancel.

use super::{UpdateOutcome, UpdatePhase, UpdateResult, UpdateService, UpdateStatus};
use crate::AppResult;
use crate::ports::{RECORD_FORMAT, RecordPhase, StagedUpdate, UpdateRecord};
use crate::services::lock;
use std::sync::Arc;

impl UpdateService {
    /// Starts applying the ready update: drains agents (or pauses them with `force`), then
    /// backs up, swaps and restarts. Returns while still draining when agents are busy; the
    /// next [`Self::tick`] continues.
    ///
    /// # Errors
    /// [`crate::AppError::Validation`] unless `version` is the offered one and the phase is
    /// `Ready` or `Draining`. A failed backup, state write or swap returns its error after the
    /// phase went back to `Ready` with the error in the status.
    pub async fn apply(self: &Arc<Self>, version: &str, force: bool) -> AppResult<UpdateStatus> {
        let phase = {
            let inner = lock(&self.inner);
            let offered = inner
                .candidate
                .as_ref()
                .is_some_and(|c| c.version == version);
            if !offered || !matches!(inner.phase, UpdatePhase::Ready | UpdatePhase::Draining) {
                return Err(Self::invalid("no such update is ready to apply"));
            }
            inner.phase
        };
        if phase == UpdatePhase::Ready {
            let busy = self.agents.begin_drain().await?;
            self.update(|inner| {
                inner.phase = UpdatePhase::Draining;
                inner.waiting_for = busy;
                inner.error = None;
            });
        }
        self.continue_drain(force).await
    }

    /// Leaves the drain (queued agents start) and returns to `Ready`.
    ///
    /// # Errors
    /// [`crate::AppError::Validation`] while the update is being applied.
    pub async fn cancel(&self) -> AppResult<UpdateStatus> {
        let phase = lock(&self.inner).phase;
        match phase {
            UpdatePhase::Applying => Err(Self::invalid("the update is already being applied")),
            UpdatePhase::Draining => {
                self.agents.end_drain().await;
                self.update(|inner| {
                    inner.phase = UpdatePhase::Ready;
                    inner.waiting_for.clear();
                });
                Ok(self.status())
            }
            _ => Ok(self.status()),
        }
    }

    /// Forgets a pending apply (phase back to `Idle`) without ending the drain, so a shutdown that
    /// follows stops the daemon instead of swapping and restarting it.
    pub fn cancel_pending_apply(&self) {
        let pending = matches!(
            lock(&self.inner).phase,
            UpdatePhase::Draining | UpdatePhase::Applying
        );
        if pending {
            self.update(|inner| {
                inner.phase = UpdatePhase::Idle;
                inner.waiting_for.clear();
            });
        }
    }

    pub(super) async fn continue_drain(self: &Arc<Self>, force: bool) -> AppResult<UpdateStatus> {
        if force {
            for (id, failure) in self.agents.pause_all().await.failures {
                tracing::warn!(agent_id = %id, %failure, "could not pause agent for update");
            }
        }
        let waiting = self.agents.waiting_for().await?;
        if !waiting.is_empty() {
            self.update(|inner| inner.waiting_for = waiting);
            return Ok(self.status());
        }
        let staged = {
            let mut inner = lock(&self.inner);
            if inner.phase != UpdatePhase::Draining {
                return Ok(self.snapshot(&inner));
            }
            inner.phase = UpdatePhase::Applying;
            inner.waiting_for.clear();
            inner.staged.clone()
        };
        self.publish();
        let Some(staged) = staged else {
            return self
                .abort_apply(Self::invalid("the staged update is missing"))
                .await;
        };
        if let Err(err) = self.prepare_record(&staged).await {
            return self.abort_apply(err).await;
        }
        if let Err(err) = self.ports.installer.swap(&staged).await {
            self.undo_swap().await;
            self.record_failed_swap(&staged.version, &err);
            return self.abort_apply(err).await;
        }
        if let Err(err) = self.ports.installer.restart().await {
            // The new binary is installed; a manual restart finishes the update. The daemon keeps
            // running, so it must accept work again.
            return self.abort_apply(err).await;
        }
        Ok(self.status())
    }

    /// Backup, resume list and the `applying` record, written before the swap.
    async fn prepare_record(&self, staged: &StagedUpdate) -> AppResult<()> {
        let backup = self.data.create_before_update().await?;
        let record = UpdateRecord {
            format: RECORD_FORMAT,
            from: self.current.clone(),
            to: staged.version.clone(),
            phase: RecordPhase::Applying,
            attempts: 0,
            backup: backup.name,
            resume: self.agents.drain_resume_list().await?,
            started_at: self.now_secs(),
            reason: None,
        };
        self.ports.state.save(&record).await
    }

    /// A failed swap must not leave an `applying` record behind. The swap itself leaves the
    /// executable as it found it, so nothing is restored here: another daemon may already have
    /// installed the new version, and putting the previous binary back would undo that.
    async fn undo_swap(&self) {
        if let Err(err) = self.ports.state.clear().await {
            tracing::warn!(%err, "could not remove the update record after a failed swap");
        }
    }

    fn record_failed_swap(&self, to: &str, err: &crate::AppError) {
        let (from, to, at) = (self.current.clone(), to.to_owned(), self.now_secs());
        let reason = err.to_string();
        self.update(|inner| {
            inner.last_result = Some(UpdateResult {
                from,
                to,
                outcome: UpdateOutcome::Failed { reason },
                at,
                not_resumed: Vec::new(),
            });
        });
    }

    async fn abort_apply(&self, err: crate::AppError) -> AppResult<UpdateStatus> {
        self.agents.end_drain().await;
        self.update(|inner| {
            inner.phase = UpdatePhase::Ready;
            inner.error = Some(err.to_string());
        });
        Err(err)
    }
}
