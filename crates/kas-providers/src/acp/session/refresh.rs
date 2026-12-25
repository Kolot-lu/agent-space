//! Timer for periodic `quota/status` refreshes inside the session loop.

use std::time::Duration;

/// Ticker for periodic `quota/status` refreshes; `None` when refresh is off.
pub(super) fn refresh_ticker(interval: Option<Duration>) -> Option<tokio::time::Interval> {
    interval.map(|interval| {
        let start = tokio::time::Instant::now() + interval;
        let mut ticker = tokio::time::interval_at(start, interval);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        ticker
    })
}

/// Waits for the next refresh tick; never resolves without a ticker.
pub(super) async fn wait_refresh(ticker: &mut Option<tokio::time::Interval>) {
    match ticker.as_mut() {
        Some(ticker) => {
            ticker.tick().await;
        }
        None => std::future::pending().await,
    }
}
