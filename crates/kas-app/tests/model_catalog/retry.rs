//! A failing discovery waits before the next automatic try; a change retries at once.

use super::{Fixture, await_ready_and_models, fixture, make_ready};
use kas_domain::{ProviderId, SecretValue};
use std::path::PathBuf;
use std::sync::Arc;
use time::{Duration, OffsetDateTime};

fn claude() -> ProviderId {
    ProviderId::new("claude").expect("id")
}

async fn failing() -> Fixture {
    let fx = fixture();
    make_ready(&fx).await;
    fx.discovery.set_error(&claude(), "boom");
    fx.service
        .refresh_if_stale(&claude())
        .await
        .expect_err("discovery fails");
    fx
}

/// What a provider status event does: ask for a refresh if the catalog is stale.
async fn events(fx: &Fixture) {
    for _ in 0..20 {
        let _ = fx.service.refresh_if_stale(&claude()).await;
    }
}

#[tokio::test]
async fn a_failed_discovery_waits_longer_each_time() {
    let fx = failing().await;
    let mut now = OffsetDateTime::UNIX_EPOCH + Duration::hours(1);
    for (attempts, minutes) in [(1, 1), (2, 5), (3, 15), (4, 60), (5, 60)] {
        now += Duration::minutes(minutes) - Duration::seconds(1);
        fx.clock.set(now);
        events(&fx).await;
        assert_eq!(fx.discovery.call_count(), attempts, "waits {minutes} min");
        now += Duration::seconds(1);
        fx.clock.set(now);
        events(&fx).await;
        assert_eq!(fx.discovery.call_count(), attempts + 1);
    }
}

#[tokio::test]
async fn a_new_key_binary_or_version_retries_at_once() {
    let fx = failing().await;

    fx.setup
        .set_api_key(&claude(), SecretValue::new("other-key").expect("secret"))
        .await
        .expect("sign in");
    events(&fx).await;
    assert_eq!(fx.discovery.call_count(), 2, "signed in anew");

    fx.setup
        .use_binary(&claude(), PathBuf::from("/bin/other-claude"))
        .await
        .expect("binary");
    events(&fx).await;
    assert_eq!(fx.discovery.call_count(), 3, "another binary");

    fx.setup_probe.set_version(Some("2.0.0".into()));
    events(&fx).await;
    assert_eq!(fx.discovery.call_count(), 4, "updated binary");
}

#[tokio::test]
async fn asking_by_hand_does_not_wait() {
    let fx = failing().await;
    fx.service
        .refresh(&claude())
        .await
        .expect_err("still failing");
    assert_eq!(fx.discovery.call_count(), 2);
}

#[tokio::test]
async fn concurrent_callers_share_one_discovery() {
    let fx = fixture();
    await_ready_and_models(&fx).await;
    let release = fx.discovery.block_next();
    let service = Arc::new(fx.service);
    let calls: Vec<_> = (0..50)
        .map(|_| {
            let service = Arc::clone(&service);
            tokio::spawn(async move { service.refresh_if_stale(&claude()).await })
        })
        .collect();
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    release.send(()).expect("release");
    for call in calls {
        call.await.expect("join").expect("refreshed");
    }
    assert_eq!(fx.discovery.call_count(), 1);
}
