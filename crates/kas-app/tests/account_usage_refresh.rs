//! Account-usage refresh: interval, freshness, backoff and manual reads, on a fake clock.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::testing::{
    ClaudeConnected, CountingUsageProbe, FixedClock, InMemoryAccountUsageRepo, RecordingEventBus,
    sample_account_usage,
};
use kas_app::{
    AccountUsageProbe, AccountUsageRefresher, AccountUsageRepo, AppError, AppEvent, AppResult,
    Clock,
};
use kas_domain::{AccountUsage, ProviderId};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;
use time::OffsetDateTime;

struct Fx {
    refresher: AccountUsageRefresher,
    probe: Arc<CountingUsageProbe>,
    clock: Arc<FixedClock>,
    repo: Arc<InMemoryAccountUsageRepo>,
    bus: RecordingEventBus,
}

fn fx() -> Fx {
    let probe = Arc::new(CountingUsageProbe::default());
    let clock = Arc::new(FixedClock::new(
        OffsetDateTime::UNIX_EPOCH + time::Duration::days(1),
    ));
    let repo = Arc::new(InMemoryAccountUsageRepo::new());
    let bus = RecordingEventBus::new();
    let refresher = AccountUsageRefresher::new(
        Arc::clone(&repo) as Arc<dyn AccountUsageRepo>,
        Arc::clone(&probe) as Arc<dyn AccountUsageProbe>,
        Arc::new(ClaudeConnected),
        Arc::new(bus.clone()),
        Arc::clone(&clock) as Arc<dyn kas_app::Clock>,
    );
    Fx {
        refresher,
        probe,
        clock,
        repo,
        bus,
    }
}

fn reads(fx: &Fx) -> usize {
    fx.probe.reads()
}

#[tokio::test]
async fn an_idle_provider_is_read_again_once_its_reading_is_old() {
    let fx = fx();
    assert_eq!(
        fx.refresher.refresh_due().await.unwrap(),
        1,
        "no reading yet"
    );
    let stored = fx.repo.list().await.unwrap();
    assert_eq!(stored[0].observed_at, fx.clock.now());
    assert!(matches!(
        fx.bus.published().last(),
        Some(AppEvent::AccountUsageChanged { .. })
    ));

    fx.clock.advance(Duration::from_mins(50));
    assert_eq!(fx.refresher.refresh_due().await.unwrap(), 0, "still fresh");
    fx.clock.advance(Duration::from_mins(11));
    assert_eq!(
        fx.refresher.refresh_due().await.unwrap(),
        1,
        "a day later it would be stale too"
    );
    assert_eq!(reads(&fx), 2);
}

#[tokio::test]
async fn a_reading_from_a_live_session_is_not_replaced() {
    let fx = fx();
    let mut live = sample_account_usage();
    live.observed_at = fx.clock.now();
    fx.repo.save(&live).await.unwrap();
    assert_eq!(fx.refresher.refresh_due().await.unwrap(), 0);
    assert_eq!(reads(&fx), 0);
}

#[tokio::test]
async fn failures_back_off_and_a_success_resets() {
    let fx = fx();
    fx.probe.set_failing(true);
    fx.refresher.refresh_due().await.unwrap();
    assert_eq!(reads(&fx), 1);
    fx.clock.advance(Duration::from_mins(4));
    fx.refresher.refresh_due().await.unwrap();
    assert_eq!(reads(&fx), 1, "first backoff is 5 minutes");
    fx.clock.advance(Duration::from_mins(2));
    fx.refresher.refresh_due().await.unwrap();
    assert_eq!(reads(&fx), 2);
    fx.clock.advance(Duration::from_mins(6));
    fx.refresher.refresh_due().await.unwrap();
    assert_eq!(reads(&fx), 2, "second backoff is 10 minutes");
    fx.clock.advance(Duration::from_mins(5));
    fx.probe.set_failing(false);
    fx.refresher.refresh_due().await.unwrap();
    assert_eq!(reads(&fx), 3);
    assert_eq!(
        fx.repo.list().await.unwrap().len(),
        1,
        "stored after recovery"
    );
}

#[tokio::test]
async fn the_refresh_button_reads_now_but_not_twice_in_a_row() {
    let fx = fx();
    fx.refresher.refresh_due().await.unwrap();
    fx.clock.advance(Duration::from_secs(60));
    assert_eq!(
        fx.refresher.refresh_now().await.unwrap(),
        1,
        "fresh reading, user asked"
    );
    assert_eq!(
        fx.refresher.refresh_now().await.unwrap(),
        0,
        "within the minimum gap"
    );
    assert_eq!(reads(&fx), 2);
}

#[derive(Default)]
struct SlowFailingProbe(std::sync::atomic::AtomicUsize);

#[async_trait::async_trait]
impl AccountUsageProbe for SlowFailingProbe {
    async fn read(&self, _: &ProviderId) -> AppResult<Option<AccountUsage>> {
        self.0.fetch_add(1, Ordering::SeqCst);
        tokio::time::sleep(Duration::from_millis(100)).await;
        Err(AppError::Provider("boom".into()))
    }
}

#[tokio::test]
async fn overlapping_requests_start_one_probe() {
    let probe = Arc::new(SlowFailingProbe::default());
    let fx = fx();
    let refresher = Arc::new(AccountUsageRefresher::new(
        fx.repo,
        Arc::clone(&probe) as Arc<dyn AccountUsageProbe>,
        Arc::new(ClaudeConnected),
        Arc::new(fx.bus),
        fx.clock,
    ));
    let calls: Vec<_> = (0..50)
        .map(|_| {
            let refresher = Arc::clone(&refresher);
            tokio::spawn(async move { refresher.refresh_now().await })
        })
        .collect();
    for call in calls {
        call.await.expect("join").expect("refresh");
    }
    assert_eq!(probe.0.load(Ordering::SeqCst), 1);
}
