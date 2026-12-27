//! Keeps account-usage readings fresh while a provider is connected, with or without agents.
//!
//! A running session refreshes its own provider's reading. When no session is open, nothing
//! did, so the reading went stale. This service reads each connected provider on a timer
//! through a short one-shot probe, backs off after errors, and can be nudged by the UI.

use crate::ports::{AccountUsageProbe, AccountUsageRepo, Clock, ConnectedProviders};
use crate::services::Delay;
use crate::services::lock;
use crate::{AppEvent, AppResult, EventBus};
use kas_domain::{AccountUsage, ProviderId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use time::{Duration as TimeDuration, OffsetDateTime};

/// Pause between checks of the periodic loop (one provider process per stale provider).
const REFRESH_TICK: Duration = Duration::from_mins(15);
/// A reading younger than this is left alone (a live session may have just written it).
const FRESH_SECS: i64 = 3600;
/// Shortest gap between two reads of one provider, even when the user asks.
const MANUAL_MIN_GAP_SECS: i64 = 30;
/// Waits after the 1st, 2nd, ... failed read of a provider; the last value repeats.
const BACKOFF_SECS: [i64; 5] = [300, 600, 1200, 2400, 3600];

struct Health {
    failures: u32,
    last_attempt: OffsetDateTime,
    retry_at: OffsetDateTime,
}

/// Periodic and on-demand account-usage reads.
pub struct AccountUsageRefresher {
    repo: Arc<dyn AccountUsageRepo>,
    probe: Arc<dyn AccountUsageProbe>,
    providers: Arc<dyn ConnectedProviders>,
    bus: Arc<dyn EventBus>,
    clock: Arc<dyn Clock>,
    health: Mutex<HashMap<ProviderId, Health>>,
    /// Held while providers are read, so overlapping requests never probe side by side.
    reading: tokio::sync::Mutex<()>,
}

impl AccountUsageRefresher {
    /// Builds the refresher; nothing runs until [`Self::run`] or [`Self::kick`].
    #[must_use]
    pub fn new(
        repo: Arc<dyn AccountUsageRepo>,
        probe: Arc<dyn AccountUsageProbe>,
        providers: Arc<dyn ConnectedProviders>,
        bus: Arc<dyn EventBus>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            repo,
            probe,
            providers,
            bus,
            clock,
            health: Mutex::new(HashMap::new()),
            reading: tokio::sync::Mutex::new(()),
        }
    }

    /// Checks every 15 minutes, forever. Spawn it once at start.
    pub async fn run(self: Arc<Self>, delay: Arc<dyn Delay>) {
        loop {
            if let Err(err) = self.refresh_due().await {
                tracing::warn!(%err, "account usage refresh failed");
            }
            delay.wait(REFRESH_TICK).await;
        }
    }

    /// Reads, in the background, every connected provider that was not read just now.
    pub fn kick(self: &Arc<Self>) {
        let this = Arc::clone(self);
        tokio::spawn(async move {
            if let Err(err) = this.refresh_now().await {
                tracing::warn!(%err, "account usage refresh failed");
            }
        });
    }

    /// Reads connected providers whose reading is old and that are not backing off.
    ///
    /// # Errors
    /// Returns storage failures from listing stored readings.
    pub async fn refresh_due(&self) -> AppResult<usize> {
        self.refresh(false).await
    }

    /// Reads every connected provider, ignoring age and backoff but not the short minimum gap.
    ///
    /// # Errors
    /// Returns storage failures from listing stored readings.
    pub async fn refresh_now(&self) -> AppResult<usize> {
        self.refresh(true).await
    }

    async fn refresh(&self, manual: bool) -> AppResult<usize> {
        let _reading = self.reading.lock().await;
        let stored = self.repo.list().await?;
        let mut done = 0;
        for provider in self.providers.connected().await {
            let last = stored.iter().find(|usage| usage.provider == provider);
            if !self.should_read(&provider, last, manual) {
                continue;
            }
            self.read_one(&provider).await;
            done += 1;
        }
        Ok(done)
    }

    fn should_read(
        &self,
        provider: &ProviderId,
        last: Option<&AccountUsage>,
        manual: bool,
    ) -> bool {
        let now = self.clock.now();
        let health = lock(&self.health);
        let seen = health.get(provider);
        if manual {
            return seen.is_none_or(|h| {
                now - h.last_attempt >= TimeDuration::seconds(MANUAL_MIN_GAP_SECS)
            });
        }
        if seen.is_some_and(|h| now < h.retry_at) {
            return false;
        }
        last.is_none_or(|usage| now - usage.observed_at >= TimeDuration::seconds(FRESH_SECS))
    }

    async fn read_one(&self, provider: &ProviderId) {
        let now = self.clock.now();
        match self.probe.read(provider).await {
            Ok(found) => {
                self.note(provider, 0, now, now + TimeDuration::seconds(FRESH_SECS));
                let Some(mut usage) = found else {
                    return;
                };
                usage.observed_at = now;
                match self.repo.save(&usage).await {
                    Ok(()) => self.bus.publish(AppEvent::AccountUsageChanged {
                        provider: provider.clone(),
                    }),
                    Err(err) => tracing::warn!(%err, %provider, "could not store account usage"),
                }
            }
            Err(err) => {
                let failures = lock(&self.health).get(provider).map_or(0, |h| h.failures) + 1;
                let index = usize::try_from(failures - 1).unwrap_or(usize::MAX);
                let wait = BACKOFF_SECS[index.min(BACKOFF_SECS.len() - 1)];
                tracing::debug!(%err, %provider, failures, "account usage read failed");
                self.note(provider, failures, now, now + TimeDuration::seconds(wait));
            }
        }
    }

    fn note(
        &self,
        provider: &ProviderId,
        failures: u32,
        now: OffsetDateTime,
        retry_at: OffsetDateTime,
    ) {
        lock(&self.health).insert(
            provider.clone(),
            Health {
                failures,
                last_attempt: now,
                retry_at,
            },
        );
    }
}
