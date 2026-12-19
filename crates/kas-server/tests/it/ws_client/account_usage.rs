//! `/ui` `ListAccountUsage` round-trip.

use super::*;
use kas_app::testing::sample_account_usage;
use kas_protocol::UsageMeterKind as WireMeterKind;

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
