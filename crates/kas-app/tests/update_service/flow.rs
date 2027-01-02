//! Check, download, skip, settings and the six-hour tick.

use super::support::{CURRENT, Fx, NEXT, fixture};
use kas_app::{InstallMode, UpdateOutcome, UpdatePhase, UpdateSettings};

#[tokio::test]
async fn nothing_offered_stays_idle_and_records_the_check() {
    let fx = fixture().await;
    let status = fx.service.check().await.unwrap();
    assert_eq!(status.phase, UpdatePhase::Idle);
    assert_eq!(status.current, CURRENT);
    assert_eq!(status.available, None);
    assert!(status.last_check_at.is_some());
    assert_eq!(fx.settings.current().last_check_at, status.last_check_at);
}

#[tokio::test]
async fn newer_version_is_downloaded_and_becomes_ready() {
    let fx = fixture().await;
    let mut events = fx.service.subscribe();
    let status = fx.ready().await;
    assert_eq!(status.available.as_deref(), Some(NEXT));
    assert_eq!(status.progress, None);
    assert!(status.can_install);
    assert_eq!(fx.feed.downloads(), 1);
    let mut phases = Vec::new();
    while let Ok(event) = events.try_recv() {
        phases.push(event.phase);
    }
    for phase in [
        UpdatePhase::Checking,
        UpdatePhase::Available,
        UpdatePhase::Downloading,
        UpdatePhase::Ready,
    ] {
        assert!(phases.contains(&phase), "missing {phase:?} in {phases:?}");
    }
}

#[tokio::test]
async fn same_or_older_versions_are_not_offered() {
    let fx = fixture().await;
    for version in [CURRENT, "1.0.9"] {
        fx.feed.offer(Some(version));
        let status = fx.service.check().await.unwrap();
        assert_eq!(status.phase, UpdatePhase::Idle, "{version}");
        assert_eq!(status.available, None);
    }
}

#[tokio::test]
async fn skipped_version_is_never_offered() {
    let fx = fixture().await;
    let mut stored = fx.settings.current();
    stored.skipped_version = Some(NEXT.to_owned());
    kas_app::UpdateSettingsStore::save(fx.settings.as_ref(), &stored)
        .await
        .unwrap();
    fx.service.start().await.unwrap();
    let status = fx.check_offering(NEXT).await;
    assert_eq!(status.phase, UpdatePhase::Idle);
    assert_eq!(fx.feed.downloads(), 0);
}

#[tokio::test]
async fn cannot_install_offers_but_does_not_download() {
    let fx = fixture().await;
    fx.installer.block_as(
        kas_app::CannotInstall::ReadOnly,
        "update with your package manager",
    );
    let status = fx.check_offering(NEXT).await;
    assert_eq!(status.phase, UpdatePhase::Available);
    assert_eq!(status.available.as_deref(), Some(NEXT));
    assert!(!status.can_install);
    assert_eq!(
        status.cannot_install,
        Some(kas_app::CannotInstall::ReadOnly)
    );
    assert_eq!(
        status.cannot_install_reason.as_deref(),
        Some("update with your package manager")
    );
    assert_eq!(fx.feed.downloads(), 0);
}

#[tokio::test]
async fn feed_failure_keeps_the_previous_status() {
    let fx = fixture().await;
    fx.ready().await;
    fx.feed.fail_check(true);
    let status = fx.service.check().await.unwrap();
    assert_eq!(status.phase, UpdatePhase::Ready);
    assert_eq!(status.available.as_deref(), Some(NEXT));
}

#[tokio::test]
async fn a_missing_release_manifest_is_not_an_error() {
    let fx = fixture().await;
    fx.feed.offer(None);
    let status = fx.service.check().await.unwrap();
    assert_eq!(status.phase, UpdatePhase::Idle);
    assert_eq!(status.available, None);
    assert_eq!(status.error, None);
    assert!(status.last_check_at.is_some());
}

#[tokio::test]
async fn a_feed_error_shows_a_short_banner_message() {
    let fx = fixture().await;
    fx.feed
        .fail_check_message("fetch the release files: HTTP 503");
    let status = fx.service.check().await.unwrap();
    assert_eq!(status.phase, UpdatePhase::Idle);
    assert_eq!(
        status.error.as_deref(),
        Some("Could not check for updates: the server answered 503")
    );
}

#[tokio::test]
async fn a_network_feed_error_shows_a_short_banner_message() {
    let fx = fixture().await;
    fx.feed
        .fail_check_message("fetch the release files: no internet connection");
    let status = fx.service.check().await.unwrap();
    assert_eq!(
        status.error.as_deref(),
        Some("Could not check for updates: no internet connection")
    );
}

#[tokio::test]
async fn an_untrusted_release_is_reported_and_keeps_the_phase() {
    let fx = fixture().await;
    fx.feed.reject_signature(true);
    let status = fx.service.check().await.unwrap();
    assert_eq!(status.phase, UpdatePhase::Idle);
    assert_eq!(status.available, None);
    assert_eq!(status.last_result, None);
    assert_eq!(
        status.error.as_deref(),
        Some("release signature check failed: signature does not match")
    );
}

#[tokio::test]
async fn failed_download_is_reported_and_not_retried() {
    let fx = fixture().await;
    fx.feed.fail_download(true);
    let status = fx.check_offering(NEXT).await;
    assert_eq!(status.phase, UpdatePhase::Available);
    assert_eq!(
        status.error.as_deref(),
        Some("runtime error: hash mismatch")
    );
    let result = status.last_result.expect("failure recorded");
    assert!(matches!(result.outcome, UpdateOutcome::Failed { .. }));
    assert_eq!((result.from.as_str(), result.to.as_str()), (CURRENT, NEXT));
    fx.advance(3600);
    fx.service.tick().await;
    assert_eq!(fx.feed.downloads(), 1, "no retry before the next check");
}

#[tokio::test]
async fn settings_are_persisted_and_published() {
    let fx = fixture().await;
    assert_eq!(fx.service.settings(), UpdateSettings::default());
    let mut events = fx.service.subscribe();
    let wanted = UpdateSettings {
        check: false,
        install: InstallMode::Manual,
    };
    fx.service.set_settings(wanted).await.unwrap();
    assert_eq!(fx.settings.current().settings, wanted);
    assert_eq!(events.try_recv().unwrap().settings, wanted);
}

#[tokio::test]
async fn tick_checks_every_six_hours_when_enabled() {
    let fx = fixture().await;
    fx.service.tick().await;
    assert!(
        fx.service.status().last_check_at.is_some(),
        "first tick checks"
    );
    let first = fx.service.status().last_check_at;
    fx.advance(5 * 3600);
    fx.service.tick().await;
    assert_eq!(fx.service.status().last_check_at, first, "not yet");
    fx.advance(3600 + 60);
    fx.service.tick().await;
    assert_ne!(fx.service.status().last_check_at, first, "six hours passed");
}

#[tokio::test]
async fn tick_does_not_check_when_checking_is_off() {
    let fx = fixture().await;
    fx.service
        .set_settings(UpdateSettings {
            check: false,
            install: InstallMode::WhenIdle,
        })
        .await
        .unwrap();
    fx.service.tick().await;
    assert_eq!(fx.service.status().last_check_at, None);
}

#[tokio::test]
async fn failed_automatic_checks_back_off_with_a_doubling_wait() {
    let fx = fixture().await;
    let checked = |fx: &Fx| fx.service.status().last_check_at.is_some();
    fx.feed.fail_check(true);
    fx.service.tick().await;
    fx.feed.fail_check(false);
    fx.advance(4 * 60);
    fx.service.tick().await;
    assert!(!checked(&fx), "waits five minutes after the first failure");
    fx.feed.fail_check(true);
    fx.advance(60);
    fx.service.tick().await;
    fx.feed.fail_check(false);
    fx.advance(9 * 60);
    fx.service.tick().await;
    assert!(!checked(&fx), "waits ten minutes after the second failure");
    fx.advance(60);
    fx.service.tick().await;
    assert!(checked(&fx), "retries once the wait is over");
}

#[tokio::test]
async fn a_manual_check_runs_during_the_backoff() {
    let fx = fixture().await;
    fx.feed.fail_check(true);
    fx.service.tick().await;
    fx.feed.fail_check(false);
    fx.service.check().await.unwrap();
    assert!(fx.service.status().last_check_at.is_some());
}
