//! Checking the feed, downloading, and the minute tick.

use super::{
    CHECK_INTERVAL_SECS, IDLE_BEFORE_APPLY_SECS, UpdateOutcome, UpdatePhase, UpdateProgress,
    UpdateResult, UpdateService, UpdateStatus,
};
use crate::AppResult;
use crate::ports::{DownloadProgress, InstallMode, ReleaseCandidate};
use crate::services::lock;
use std::sync::Arc;

/// Wait before the first automatic retry after a failed check; it doubles up to the interval.
const FIRST_RETRY_SECS: i64 = 5 * 60;

/// Seconds to wait after `failures` failed checks in a row.
fn retry_delay(failures: u32) -> i64 {
    let doublings = failures.saturating_sub(1).min(16);
    FIRST_RETRY_SECS
        .saturating_mul(1_i64 << doublings)
        .min(CHECK_INTERVAL_SECS)
}

impl UpdateService {
    /// Asks the feed for a newer release and, when one is offered and this build may install,
    /// downloads it. A feed error keeps the previous status. Does nothing while a download,
    /// drain or apply is under way.
    ///
    /// # Errors
    /// Storage failures while saving `last_check_at`.
    pub async fn check(self: &Arc<Self>) -> AppResult<UpdateStatus> {
        let before = {
            let mut inner = lock(&self.inner);
            if !matches!(inner.phase, UpdatePhase::Idle | UpdatePhase::Available) {
                return Ok(self.snapshot(&inner));
            }
            let before = inner.phase;
            inner.phase = UpdatePhase::Checking;
            before
        };
        self.publish();
        let found = match self.ports.feed.latest_after(&self.current).await {
            Ok(found) => found,
            Err(err) => {
                tracing::warn!(%err, "update check failed");
                // A rejected signature or checksum list means the release is untrusted: say so.
                let untrusted = match &err {
                    crate::AppError::Validation(reason) => {
                        Some(format!("release signature check failed: {reason}"))
                    }
                    _ => None,
                };
                let banner =
                    untrusted.or_else(|| Some(super::check_message::check_banner_message(&err)));
                let now = self.now_secs();
                self.update(|inner| {
                    inner.phase = before;
                    inner.failed_checks = inner.failed_checks.saturating_add(1);
                    inner.retry_at = Some(now + retry_delay(inner.failed_checks));
                    inner.error = banner;
                });
                return Ok(self.status());
            }
        };
        let skipped = lock(&self.inner).stored.skipped_version.clone();
        let candidate = found.filter(|c| {
            self.newer_than_current(&c.version) && skipped.as_deref() != Some(&c.version)
        });
        let now = self.now_secs();
        {
            let mut inner = lock(&self.inner);
            inner.failed_checks = 0;
            inner.retry_at = None;
        }
        self.save_stored(|stored| stored.last_check_at = Some(now))
            .await?;
        let Some(candidate) = candidate else {
            self.update(|inner| {
                inner.phase = UpdatePhase::Idle;
                inner.candidate = None;
                inner.error = None;
            });
            return Ok(self.status());
        };
        self.update(|inner| {
            inner.phase = UpdatePhase::Available;
            inner.candidate = Some(candidate.clone());
            inner.error = None;
        });
        if self.ports.installer.can_install().is_ok() {
            self.download(candidate).await;
        }
        Ok(self.status())
    }

    async fn download(self: &Arc<Self>, candidate: ReleaseCandidate) {
        self.update(|inner| {
            inner.phase = UpdatePhase::Downloading;
            inner.progress = Some(UpdateProgress {
                done_bytes: 0,
                total_bytes: candidate.size,
            });
        });
        let this = Arc::clone(self);
        let progress: DownloadProgress = Arc::new(move |done_bytes, total_bytes| {
            this.update(|inner| {
                inner.progress = Some(UpdateProgress {
                    done_bytes,
                    total_bytes,
                });
            });
        });
        match self.ports.feed.download(&candidate, progress).await {
            Ok(staged) => self.update(|inner| {
                inner.phase = UpdatePhase::Ready;
                inner.staged = Some(staged);
                inner.progress = None;
            }),
            Err(err) => {
                tracing::warn!(%err, version = %candidate.version, "update download failed");
                let reason = err.to_string();
                let at = self.now_secs();
                let from = self.current.clone();
                self.update(|inner| {
                    inner.phase = UpdatePhase::Available;
                    inner.progress = None;
                    inner.error = Some(reason.clone());
                    inner.last_result = Some(UpdateResult {
                        from,
                        to: candidate.version,
                        outcome: UpdateOutcome::Failed { reason },
                        at,
                        not_resumed: Vec::new(),
                    });
                });
            }
        }
    }

    /// One scheduler step; the daemon calls it every minute. Finishes a drain that has no busy
    /// agent left, applies a ready update after two idle minutes in `WhenIdle` mode, and
    /// checks the feed every six hours when `check` is on. After a failed check the next
    /// automatic one waits 5 minutes, doubling per failure up to six hours. Errors are logged.
    pub async fn tick(self: &Arc<Self>) {
        let (phase, settings, last_check, retry_at) = {
            let inner = lock(&self.inner);
            (
                inner.phase,
                inner.stored.settings,
                inner.stored.last_check_at,
                inner.retry_at,
            )
        };
        let now = self.now_secs();
        let check_due = last_check.is_none_or(|at| now - at >= CHECK_INTERVAL_SECS)
            && retry_at.is_none_or(|at| now >= at);
        let result = match phase {
            UpdatePhase::Draining => self.continue_drain(false).await.map(|_| ()),
            UpdatePhase::Ready if settings.install == InstallMode::WhenIdle => {
                self.apply_when_idle().await
            }
            UpdatePhase::Idle | UpdatePhase::Available if settings.check && check_due => {
                self.check().await.map(|_| ())
            }
            _ => Ok(()),
        };
        if let Err(err) = result {
            tracing::warn!(%err, "update tick failed");
        }
    }

    async fn apply_when_idle(self: &Arc<Self>) -> AppResult<()> {
        if !self.agents.busy_agents().await?.is_empty() {
            lock(&self.inner).idle_since = None;
            return Ok(());
        }
        let now = self.ports.clock.now();
        let (since, version) = {
            let mut inner = lock(&self.inner);
            let since = *inner.idle_since.get_or_insert(now);
            (since, inner.candidate.as_ref().map(|c| c.version.clone()))
        };
        match version {
            Some(version) if (now - since).whole_seconds() >= IDLE_BEFORE_APPLY_SECS => {
                self.apply(&version, false).await.map(|_| ())
            }
            _ => Ok(()),
        }
    }
}
