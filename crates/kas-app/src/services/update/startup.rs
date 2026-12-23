//! Startup decision, health confirmation and rollback bookkeeping.

use super::{UpdateOutcome, UpdatePhase, UpdateResult, UpdateService};
use crate::AppResult;
use crate::ports::{RecordPhase, UpdateRecord, UpdateStateFile};
use crate::services::lock;

/// Start attempts allowed for a new binary; one more means rollback.
pub const MAX_ATTEMPTS: u32 = 2;

/// What the daemon does at startup, decided from `update-state.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartupAction {
    /// No update in flight.
    Normal,
    /// First starts of a new binary: serve, and call [`UpdateService::confirm`] once healthy.
    Watch,
    /// Restore the previous binary and the backup, then call [`mark_rolled_back`] and restart.
    Rollback {
        /// Why.
        reason: String,
    },
}

/// Counts this start of an `applying` update (saved first) and decides.
///
/// # Errors
/// State file read or write failures.
pub async fn on_startup(state: &dyn UpdateStateFile) -> AppResult<StartupAction> {
    let Some(mut record) = state.load().await? else {
        return Ok(StartupAction::Normal);
    };
    if record.phase != RecordPhase::Applying {
        return Ok(StartupAction::Normal);
    }
    record.attempts += 1;
    state.save(&record).await?;
    if record.attempts > MAX_ATTEMPTS {
        return Ok(StartupAction::Rollback {
            reason: format!(
                "the new version did not start {} times in a row",
                record.attempts
            ),
        });
    }
    Ok(StartupAction::Watch)
}

/// Decision when the store cannot be opened or migrated: roll back while an update is
/// `applying`, otherwise [`StartupAction::Normal`] (the daemon exits as before).
///
/// # Errors
/// State file read failures.
pub async fn on_store_failure(
    state: &dyn UpdateStateFile,
    error: &str,
) -> AppResult<StartupAction> {
    Ok(match state.load().await? {
        Some(record) if record.phase == RecordPhase::Applying => StartupAction::Rollback {
            reason: format!("the new version could not open the database: {error}"),
        },
        _ => StartupAction::Normal,
    })
}

/// Marks the record `rolled_back` with `reason` (terminal) and returns it.
///
/// # Errors
/// State file failures.
pub async fn mark_rolled_back(
    state: &dyn UpdateStateFile,
    reason: &str,
) -> AppResult<Option<UpdateRecord>> {
    let Some(mut record) = state.load().await? else {
        return Ok(None);
    };
    record.phase = RecordPhase::RolledBack;
    record.reason = Some(reason.to_owned());
    state.save(&record).await?;
    Ok(Some(record))
}

impl UpdateService {
    /// Startup step after `recover_after_crash`, with the store open: resumes the listed agents
    /// of an `applying` or `rolled_back` record (once) and, for a rollback, records the result
    /// and never offers the failed version again.
    ///
    /// # Errors
    /// State file or settings storage failures.
    pub async fn after_restart(&self) -> AppResult<()> {
        let Some(mut record) = self
            .open_record(|phase| phase != RecordPhase::Confirmed)
            .await?
        else {
            return Ok(());
        };
        let resumed = self.agents.resume_after_update(&record.resume).await;
        if !record.resume.is_empty() {
            record.resume.clear();
            self.ports.state.save(&record).await?;
        }
        if record.phase == RecordPhase::RolledBack {
            let reason = record.reason.clone().unwrap_or_default();
            let result = self.result_for(
                &record,
                UpdateOutcome::RolledBack { reason },
                resumed.not_resumed,
            );
            let to = record.to.clone();
            self.save_stored(|stored| stored.skipped_version = Some(to))
                .await?;
            self.update(|inner| inner.last_result = Some(result));
        } else {
            lock(&self.inner).not_resumed = resumed.not_resumed;
        }
        Ok(())
    }

    /// The new binary stayed healthy: closes the record (`confirmed`), cleans up and records
    /// [`UpdateOutcome::Applied`]. Does nothing unless an update is `applying`.
    ///
    /// # Errors
    /// State file failures.
    pub async fn confirm(&self) -> AppResult<()> {
        let Some(mut record) = self
            .open_record(|phase| phase == RecordPhase::Applying)
            .await?
        else {
            return Ok(());
        };
        record.phase = RecordPhase::Confirmed;
        self.ports.state.save(&record).await?;
        if let Err(err) = self.ports.installer.cleanup().await {
            tracing::warn!(%err, "could not remove staged update files");
        }
        let not_resumed = std::mem::take(&mut lock(&self.inner).not_resumed);
        let result = self.result_for(&record, UpdateOutcome::Applied, not_resumed);
        self.update(|inner| {
            inner.phase = UpdatePhase::Idle;
            inner.last_result = Some(result);
        });
        Ok(())
    }

    /// The stored record, when it exists and `wanted` accepts its phase.
    async fn open_record(
        &self,
        wanted: impl Fn(RecordPhase) -> bool,
    ) -> AppResult<Option<UpdateRecord>> {
        Ok(self
            .ports
            .state
            .load()
            .await?
            .filter(|record| wanted(record.phase)))
    }

    fn result_for(
        &self,
        record: &UpdateRecord,
        outcome: UpdateOutcome,
        not_resumed: Vec<kas_domain::AgentId>,
    ) -> UpdateResult {
        UpdateResult {
            from: record.from.clone(),
            to: record.to.clone(),
            outcome,
            at: self.now_secs(),
            not_resumed,
        }
    }
}
