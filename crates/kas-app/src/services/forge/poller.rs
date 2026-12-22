//! One tokio task per connected project: cycle, wait, back off on errors.

use super::service::ForgeService;
use crate::{AppError, AppResult};
use kas_domain::{FORGE_POLL_MAX_SECS, FORGE_POLL_SECS, ProjectId};
use std::sync::Arc;
use std::time::Duration;

/// Wait before the next cycle: the normal interval after success, doubling up to
/// `FORGE_POLL_MAX_SECS` after errors. A rate limit's `retry after Ns` is a lower bound.
#[must_use]
pub fn next_wait(previous: Duration, error: Option<&AppError>) -> Duration {
    let Some(error) = error else {
        return Duration::from_secs(FORGE_POLL_SECS);
    };
    let doubled = previous
        .saturating_mul(2)
        .max(Duration::from_secs(FORGE_POLL_SECS));
    let asked = match error {
        AppError::Busy(text) => retry_after(text).unwrap_or_default(),
        _ => Duration::ZERO,
    };
    doubled
        .max(asked)
        .min(Duration::from_secs(FORGE_POLL_MAX_SECS))
}

fn retry_after(text: &str) -> Option<Duration> {
    let rest = text.split("retry after").nth(1)?;
    let digits: String = rest
        .trim_start()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok().map(Duration::from_secs)
}

impl ForgeService {
    /// Starts pollers for every project that has a forge connection.
    ///
    /// # Errors
    /// Storage failures while listing projects.
    pub async fn resume(&self) -> AppResult<()> {
        for project in self.deps.projects.list().await? {
            if project.forge().connection().is_some() {
                self.start_poller(project.id());
            }
        }
        Ok(())
    }

    /// Runs one cycle now (issue import, pull requests, threads, CI, merge).
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the project is missing, [`AppError::Validation`] when it is
    /// not connected, or the first forge/storage failure of the cycle.
    pub async fn sync_now(&self, project: ProjectId) -> AppResult<()> {
        if self.run_cycle(project).await? {
            Ok(())
        } else {
            Err(AppError::Validation("forge is not connected".into()))
        }
    }

    pub(super) fn start_poller(&self, project: ProjectId) {
        let Some(service) = self.self_weak.upgrade() else {
            return;
        };
        let handle = tokio::spawn(async move { poll_loop(service, project).await });
        self.track(project, handle);
    }
}

async fn poll_loop(service: Arc<ForgeService>, project: ProjectId) {
    let mut wait = Duration::from_secs(FORGE_POLL_SECS);
    loop {
        let result = service.run_cycle(project).await;
        if let Err(err) = &result {
            tracing::warn!(%project, %err, "forge poll cycle failed");
        }
        if matches!(result, Ok(false) | Err(AppError::NotFound { .. })) {
            return;
        }
        wait = next_wait(wait, result.as_ref().err());
        service.delay.wait(wait).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(value: u64) -> Duration {
        Duration::from_secs(value)
    }

    #[test]
    fn success_resets_to_the_normal_interval() {
        assert_eq!(next_wait(secs(480), None), secs(FORGE_POLL_SECS));
    }

    #[test]
    fn errors_double_up_to_the_cap() {
        let err = AppError::Runtime("down".into());
        let mut wait = secs(FORGE_POLL_SECS);
        let mut seen = Vec::new();
        for _ in 0..6 {
            wait = next_wait(wait, Some(&err));
            seen.push(wait.as_secs());
        }
        assert_eq!(seen, vec![120, 240, 480, 900, 900, 900]);
    }

    #[test]
    fn rate_limit_hint_is_a_lower_bound() {
        let busy = AppError::Busy("rate limited, retry after 600s".into());
        assert_eq!(next_wait(secs(60), Some(&busy)), secs(600));
        let huge = AppError::Busy("retry after 99999s".into());
        assert_eq!(next_wait(secs(60), Some(&huge)), secs(FORGE_POLL_MAX_SECS));
    }
}
