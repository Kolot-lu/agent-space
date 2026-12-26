//! Idle exit of an app-started daemon: once no UI client is connected, the user did not ask to
//! keep it running, and no work is pending for long enough, it shuts itself down.

use crate::pending_work::WorkProbe;
use crate::{ShutdownHandle, UiServer};
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::Instant;

/// How long the daemon waits idle before it exits, and how often it looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdleExit {
    /// Continuous idle time before the shutdown.
    pub timeout: Duration,
    /// Time between two checks.
    pub interval: Duration,
}

impl IdleExit {
    /// Exits after `timeout` idle, checking every quarter of it (between 250 ms and 30 s).
    #[must_use]
    pub fn after(timeout: Duration) -> Self {
        let interval = (timeout / 4).clamp(Duration::from_millis(250), Duration::from_secs(30));
        Self { timeout, interval }
    }
}

impl Default for IdleExit {
    fn default() -> Self {
        Self::after(Duration::from_mins(10))
    }
}

impl UiServer {
    /// A task that requests the graceful shutdown once the daemon was idle for `timing.timeout`:
    /// no UI client, no keep-running choice, and nothing pending (a busy agent, a queued start,
    /// a provider-limit wait, a running or queued command, an active merge, an update being
    /// installed). It ends early when a shutdown was requested elsewhere.
    pub fn idle_exit_task(&self, timing: IdleExit) -> impl Future<Output = ()> + Send + 'static {
        let pending = WorkProbe::new(
            self.deps.clone(),
            Arc::clone(&self.agents),
            Arc::clone(&self.commands),
            Arc::clone(&self.merge_queue),
            Arc::clone(&self.update),
        );
        let shutdown = self.shutdown.clone();
        run(shutdown, pending, timing)
    }
}

async fn run(shutdown: ShutdownHandle, pending: WorkProbe, timing: IdleExit) {
    let mut clock = IdleClock::default();
    loop {
        tokio::select! {
            () = tokio::time::sleep(timing.interval) => {}
            () = shutdown.wait() => return,
        }
        let idle = shutdown.clients() == 0 && !shutdown.keep_running() && !pending.any().await;
        let now = Instant::now();
        let visit = shutdown.last_client_activity();
        if clock.observe(idle, now, visit) >= timing.timeout {
            tracing::info!("no app and no pending work; the app-started daemon stops");
            shutdown.request();
            return;
        }
    }
}

/// Measures continuous idle time from a series of observations.
#[derive(Debug, Default)]
struct IdleClock {
    since: Option<Instant>,
}

impl IdleClock {
    /// Records one observation; returns how long the daemon has been idle (zero when busy).
    /// `visit` is when a client last connected or left: idle time never starts before it, so a
    /// visit that began and ended between two observations still restarts the timer.
    fn observe(&mut self, idle: bool, now: Instant, visit: Option<Instant>) -> Duration {
        if !idle {
            self.since = None;
            return Duration::ZERO;
        }
        let since = *self.since.get_or_insert(now);
        now.saturating_duration_since(visit.map_or(since, |visit| since.max(visit)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_interval_follows_the_timeout_within_bounds() {
        assert_eq!(IdleExit::default().interval, Duration::from_secs(30));
        assert_eq!(
            IdleExit::after(Duration::from_secs(8)).interval,
            Duration::from_secs(2)
        );
        assert_eq!(
            IdleExit::after(Duration::ZERO).interval,
            Duration::from_millis(250)
        );
    }

    #[test]
    fn idle_time_grows_while_idle_and_resets_on_work() {
        let start = Instant::now();
        let mut clock = IdleClock::default();
        assert_eq!(clock.observe(true, start, None), Duration::ZERO);
        let later = start + Duration::from_secs(90);
        assert_eq!(clock.observe(true, later, None), Duration::from_secs(90));
        assert_eq!(clock.observe(false, later, None), Duration::ZERO);
        let again = later + Duration::from_secs(5);
        assert_eq!(clock.observe(true, again, None), Duration::ZERO);
        assert_eq!(
            clock.observe(true, again + Duration::from_secs(1), None),
            Duration::from_secs(1)
        );
    }

    #[test]
    fn a_visit_between_two_checks_restarts_the_idle_time() {
        let start = Instant::now();
        let mut clock = IdleClock::default();
        assert_eq!(clock.observe(true, start, None), Duration::ZERO);
        let visit = start + Duration::from_secs(20);
        let later = start + Duration::from_secs(30);
        assert_eq!(
            clock.observe(true, later, Some(visit)),
            Duration::from_secs(10),
            "counted from the visit, not from the first check"
        );
    }
}
