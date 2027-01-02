use super::*;
use kas_protocol::{CannotInstall, InstallMode, UpdatePhase, UpdateSettings, UpdateStatus};

async fn open(harness: &UiHarness) -> kas_server::testing::WsStream {
    let mut ws = connect(&harness.url).await;
    send_client(&mut ws, &hello_message("secret", "update-test")).await;
    expect_welcome(&mut ws).await;
    ws
}

async fn status_of(
    ws: &mut kas_server::testing::WsStream,
    id: u32,
    command: Command,
) -> UpdateStatus {
    send_request(ws, RequestId(id), command).await;
    match expect_success(ws, RequestId(id)).await {
        Outcome::Success {
            output: CommandOutput::UpdateStatus { status },
        } => status,
        other => panic!("expected an update status, got {other:?}"),
    }
}

async fn failure_of(
    ws: &mut kas_server::testing::WsStream,
    id: u32,
    command: Command,
) -> ErrorCode {
    send_request(ws, RequestId(id), command).await;
    match expect_success(ws, RequestId(id)).await {
        Outcome::Failure { error } => error.code,
        Outcome::Success { output } => panic!("expected a failure, got {output:?}"),
    }
}

#[tokio::test]
async fn a_fresh_daemon_reports_idle_and_its_version() {
    let harness = serve("secret").await;
    let mut ws = open(&harness).await;
    let status = status_of(&mut ws, 1, Command::GetUpdateStatus).await;
    assert_eq!(status.current, "1.1.0");
    assert_eq!(status.phase, UpdatePhase::Idle);
    assert_eq!(status.available, None);
    assert!(status.can_install);
    assert_eq!(status.settings.install, InstallMode::WhenIdle);
}

#[tokio::test]
async fn check_downloads_an_offered_version_and_becomes_ready() {
    let harness = serve("secret").await;
    harness.update.feed.offer(Some("1.2.0"));
    let mut ws = open(&harness).await;
    let status = status_of(&mut ws, 1, Command::CheckForUpdate).await;
    assert_eq!(status.phase, UpdatePhase::Ready);
    assert_eq!(status.available.as_deref(), Some("1.2.0"));
    assert!(status.last_check_at.is_some());
    assert_eq!(harness.update.feed.downloads(), 1);
}

#[tokio::test]
async fn a_blocked_build_reports_why_it_cannot_install() {
    let harness = serve("secret").await;
    harness
        .update
        .installer
        .block_as(kas_app::CannotInstall::DevBuild, "development build");
    harness.update.feed.offer(Some("1.2.0"));
    let mut ws = open(&harness).await;
    let status = status_of(&mut ws, 1, Command::CheckForUpdate).await;
    assert!(!status.can_install);
    assert_eq!(status.cannot_install, Some(CannotInstall::DevBuild));
    assert_eq!(
        status.cannot_install_reason.as_deref(),
        Some("development build")
    );
    assert_eq!(status.phase, UpdatePhase::Available);
    assert_eq!(harness.update.feed.downloads(), 0);
}

#[tokio::test]
async fn status_changes_are_pushed_as_events() {
    let harness = serve("secret").await;
    harness.update.feed.offer(Some("1.2.0"));
    let mut ws = open(&harness).await;
    send_request(&mut ws, RequestId(1), Command::CheckForUpdate).await;
    let mut phases = Vec::new();
    while phases.last() != Some(&UpdatePhase::Ready) {
        if let ServerMessage::Event {
            event: Event::UpdateStateChanged(status),
        } = recv_server(&mut ws).await
        {
            phases.push(status.phase);
        }
    }
    assert!(phases.contains(&UpdatePhase::Checking), "{phases:?}");
    assert!(phases.contains(&UpdatePhase::Downloading), "{phases:?}");
}

#[tokio::test]
async fn apply_validates_the_version_and_the_phase() {
    let harness = serve("secret").await;
    let mut ws = open(&harness).await;
    let apply = |version: &str| Command::ApplyUpdate {
        version: version.into(),
        force: false,
    };
    // Nothing is ready yet.
    assert_eq!(
        failure_of(&mut ws, 1, apply("1.2.0")).await,
        ErrorCode::BadRequest
    );
    harness.update.feed.offer(Some("1.2.0"));
    status_of(&mut ws, 2, Command::CheckForUpdate).await;
    // Ready, but for another version.
    assert_eq!(
        failure_of(&mut ws, 3, apply("9.9.9")).await,
        ErrorCode::BadRequest
    );
    assert_eq!(harness.update.installer_calls(), Vec::<String>::new());
}

#[tokio::test]
async fn apply_swaps_and_restarts_when_no_agent_is_busy() {
    let harness = serve("secret").await;
    harness.update.feed.offer(Some("1.2.0"));
    let mut ws = open(&harness).await;
    status_of(&mut ws, 1, Command::CheckForUpdate).await;
    let status = status_of(
        &mut ws,
        2,
        Command::ApplyUpdate {
            version: "1.2.0".into(),
            force: false,
        },
    )
    .await;
    assert_eq!(status.phase, UpdatePhase::Applying);
    let calls = harness.update.installer_calls();
    assert!(calls.contains(&"swap:1.2.0".to_owned()), "{calls:?}");
    assert_eq!(calls.last().map(String::as_str), Some("restart"));
}

#[tokio::test]
async fn cancel_without_a_drain_changes_nothing() {
    let harness = serve("secret").await;
    harness.update.feed.offer(Some("1.2.0"));
    let mut ws = open(&harness).await;
    status_of(&mut ws, 1, Command::CheckForUpdate).await;
    let status = status_of(&mut ws, 2, Command::CancelUpdate).await;
    assert_eq!(status.phase, UpdatePhase::Ready);
}

#[tokio::test]
async fn settings_are_stored_and_returned() {
    let harness = serve("secret").await;
    let mut ws = open(&harness).await;
    let wanted = UpdateSettings {
        check: false,
        install: InstallMode::Manual,
    };
    send_request(
        &mut ws,
        RequestId(1),
        Command::SetUpdateSettings { settings: wanted },
    )
    .await;
    match expect_success(&mut ws, RequestId(1)).await {
        Outcome::Success {
            output: CommandOutput::UpdateSettings { settings },
        } => assert_eq!(settings, wanted),
        other => panic!("expected settings, got {other:?}"),
    }
    let status = status_of(&mut ws, 2, Command::GetUpdateStatus).await;
    assert_eq!(status.settings, wanted);
}
