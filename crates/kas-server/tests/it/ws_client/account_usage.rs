//! `/ui` `ListAccountUsage` and `RefreshAccountUsage` round-trips.

use super::*;
use kas_app::testing::sample_account_usage;
use kas_app::testing::{ClaudeConnected, CountingUsageProbe, FixedClock, RecordingEventBus};
use kas_app::{AccountUsageProbe, AccountUsageRefresher, Clock, EventBus};
use kas_protocol::UsageMeterKind as WireMeterKind;
use std::sync::Arc;
use std::time::Duration;

#[tokio::test]
async fn list_account_usage_returns_stored_snapshots() {
    let harness = serve("secret").await;
    harness
        .deps
        .account_usage
        .save(&sample_account_usage())
        .await
        .expect("save");
    let mut ws = connect(&harness.url).await;
    send_client(&mut ws, &hello("secret", PROTOCOL_VERSION)).await;
    expect_welcome(&mut ws).await;
    send_request(&mut ws, RequestId(1), Command::ListAccountUsage).await;
    let Outcome::Success {
        output: CommandOutput::AccountUsage { usage },
    } = expect_success(&mut ws, RequestId(1)).await
    else {
        panic!("expected AccountUsage");
    };
    assert_eq!(usage.len(), 1);
    assert_eq!(usage[0].provider, "claude");
    assert_eq!(usage[0].pools[0].meters[0].kind, WireMeterKind::Window5h);
    assert_eq!(usage[0].pools[0].meters[0].used_percent, Some(62.0));
}

/// Listing must never read providers: the UI lists again on every `account_usage_changed`, so a
/// list that read would feed itself. Only the explicit refresh command reads, once per gap.
#[tokio::test]
async fn only_the_refresh_command_reads_providers() {
    let harness = serve("secret").await;
    let probe = Arc::new(CountingUsageProbe::default());
    let refresher = Arc::new(AccountUsageRefresher::new(
        Arc::clone(&harness.deps.account_usage),
        Arc::clone(&probe) as Arc<dyn AccountUsageProbe>,
        Arc::new(ClaudeConnected),
        Arc::new(RecordingEventBus::new()) as Arc<dyn EventBus>,
        Arc::new(FixedClock::new(time::OffsetDateTime::UNIX_EPOCH)) as Arc<dyn Clock>,
    ));
    assert!(harness.deps.account_usage_refresh.set(refresher).is_ok());
    let mut ws = connect(&harness.url).await;
    send_client(&mut ws, &hello("secret", PROTOCOL_VERSION)).await;
    expect_welcome(&mut ws).await;

    for id in 1..=3 {
        send_request(&mut ws, RequestId(id), Command::ListAccountUsage).await;
        expect_success(&mut ws, RequestId(id)).await;
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(probe.reads(), 0, "list alone never reads");

    send_request(&mut ws, RequestId(10), Command::RefreshAccountUsage).await;
    expect_success(&mut ws, RequestId(10)).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(probe.reads(), 1, "refresh reads once");

    // The changed event makes the UI list again; that must not read again.
    send_request(&mut ws, RequestId(11), Command::ListAccountUsage).await;
    expect_success(&mut ws, RequestId(11)).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(probe.reads(), 1, "no loop");
}
