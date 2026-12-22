//! Poller start, stop and backoff.

use super::support::{TestDelay, forge_fx};
use kas_app::AppError;
use std::sync::Arc;
use std::time::Duration;

#[allow(clippy::panic)]
async fn until(mut done: impl FnMut() -> bool) {
    for _ in 0..400 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("condition not reached");
}

#[tokio::test]
async fn poller_backs_off_on_errors_and_recovers() {
    let fx = forge_fx().await;
    let delay = TestDelay::new(5);
    let svc = super::support::with_delay(&fx, Arc::clone(&delay));
    fx.forge
        .fail_times(3, AppError::Runtime("forge is down".into()));
    svc.resume().await.expect("resume");
    assert!(svc.is_polling(fx.fx.project));
    until(|| delay.waits().len() >= 5).await;
    assert_eq!(delay.waits(), vec![120, 240, 480, 60, 60]);
    svc.shutdown();
}

#[tokio::test]
async fn rate_limit_hint_sets_the_wait() {
    let fx = forge_fx().await;
    let delay = TestDelay::new(1);
    let svc = super::support::with_delay(&fx, Arc::clone(&delay));
    fx.forge
        .fail_times(1, AppError::Busy("rate limited, retry after 600s".into()));
    svc.resume().await.expect("resume");
    until(|| !delay.waits().is_empty()).await;
    assert_eq!(delay.waits(), vec![600]);
    svc.shutdown();
}

#[tokio::test]
async fn disconnect_stops_the_poller_and_keeps_links() {
    let fx = forge_fx().await;
    let svc = super::support::with_delay(&fx, TestDelay::new(1));
    svc.resume().await.expect("resume");
    assert!(svc.is_polling(fx.fx.project));
    svc.disconnect(fx.fx.project).await.expect("disconnect");
    assert!(!svc.is_polling(fx.fx.project));
    let settings = svc.settings(fx.fx.project).await.expect("settings");
    assert!(settings.connection().is_none());
    assert_eq!(settings.import_label(), Some("kas"), "options survive");
}
