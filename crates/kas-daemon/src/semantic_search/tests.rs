#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::ProgressThrottle;
use kas_app::ports::EmbedderStatus;
use std::time::{Duration, Instant};

#[test]
fn download_progress_emits_on_five_percent_and_not_faster_without_a_step() {
    let mut throttle = ProgressThrottle::default();
    let start = Instant::now();
    assert!(throttle.allow(
        &EmbedderStatus::Downloading {
            done: 0,
            total: Some(100),
        },
        start,
    ));
    assert!(!throttle.allow(
        &EmbedderStatus::Downloading {
            done: 1,
            total: Some(100),
        },
        start + Duration::from_millis(100),
    ));
    assert!(throttle.allow(
        &EmbedderStatus::Downloading {
            done: 5,
            total: Some(100),
        },
        start + Duration::from_millis(200),
    ));
    assert!(throttle.allow(
        &EmbedderStatus::Downloading {
            done: 6,
            total: Some(100),
        },
        start + Duration::from_millis(1_300),
    ));
}

#[test]
fn ready_and_failed_publish_when_the_state_changes() {
    let mut throttle = ProgressThrottle::default();
    let start = Instant::now();
    assert!(throttle.allow(&EmbedderStatus::Ready, start));
    assert!(!throttle.allow(&EmbedderStatus::Ready, start + Duration::from_millis(10)));
    assert!(throttle.allow(
        &EmbedderStatus::Failed {
            reason: "download failed".into(),
        },
        start + Duration::from_millis(20),
    ));
}

#[tokio::test]
async fn retry_after_failure_restarts_the_load() {
    let (switch, loads) = enabled_switch(1, 0);
    assert!(switch.prepare().await.is_err());
    assert!(matches!(
        kas_app::ports::Embedder::status(switch.as_ref()).await,
        EmbedderStatus::Failed { .. }
    ));
    switch.prepare().await.expect("retry");
    assert_eq!(
        kas_app::ports::Embedder::status(switch.as_ref()).await,
        EmbedderStatus::Ready
    );
    assert_eq!(loads.load(std::sync::atomic::Ordering::SeqCst), 2);
}

#[tokio::test]
async fn turning_off_during_download_reports_disabled() {
    let (switch, _loads) = enabled_switch(0, 120);
    let running = {
        let switch = std::sync::Arc::clone(&switch);
        tokio::spawn(async move { switch.prepare().await })
    };
    wait_until_downloading(switch.as_ref()).await;
    switch.set_enabled(false);
    assert_eq!(
        kas_app::ports::Embedder::status(switch.as_ref()).await,
        EmbedderStatus::Disabled
    );
    let _ = running.await;
    assert_eq!(
        kas_app::ports::Embedder::status(switch.as_ref()).await,
        EmbedderStatus::Disabled
    );
}

fn enabled_switch(
    fail_times: usize,
    delay_ms: u64,
) -> (
    std::sync::Arc<kas_embed::SwitchableEmbedder>,
    std::sync::Arc<std::sync::atomic::AtomicUsize>,
) {
    let loads = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let local = std::sync::Arc::new(kas_embed::LocalEmbedder::scripted_for_tests(
        fail_times,
        delay_ms,
        std::sync::Arc::clone(&loads),
    ));
    let switch = std::sync::Arc::new(kas_embed::SwitchableEmbedder::from_local(local, true));
    (switch, loads)
}

async fn wait_until_downloading(switch: &kas_embed::SwitchableEmbedder) {
    tokio::time::timeout(Duration::from_secs(1), async {
        loop {
            if matches!(
                kas_app::ports::Embedder::status(switch).await,
                EmbedderStatus::Downloading { .. }
            ) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("download started");
}
