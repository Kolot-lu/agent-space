use super::*;
use std::time::Duration;

#[tokio::test]
async fn second_concurrent_install_is_rejected() {
    let fixture = fixture();
    let claude = provider("claude");
    arm_slow_install(&fixture, &claude, 300);
    fixture.service.install(&claude).await.expect("first");
    let err = fixture.service.install(&claude).await.expect_err("second");
    assert!(matches!(err, AppError::Validation(message) if message.contains("already installing")));
    let _ = fixture.service.cancel_install(&claude).await;
}

#[tokio::test]
async fn concurrent_install_during_planning_rejects_second() {
    let fixture = fixture();
    let claude = provider("claude");
    fixture
        .planner
        .set_plan(sample_plan(claude.clone(), "1.0.0", "claude"));
    let release = fixture.planner.block_latest();
    let (first_result, second_result, ()) = tokio::join!(
        fixture.service.install(&claude),
        async {
            // First caller must reserve and block inside the planner before we contend.
            tokio::time::sleep(Duration::from_millis(50)).await;
            fixture.service.install(&claude).await
        },
        async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            let _ = release.send(());
        },
    );
    assert!(
        first_result.is_ok(),
        "first install must succeed: {first_result:?}"
    );
    assert!(
        matches!(
            second_result,
            Err(AppError::Validation(ref message)) if message.contains("already installing")
        ),
        "second install must fail while first is planning, got {second_result:?}"
    );
    wait_until(&fixture, &claude, |status| {
        status.state == ProviderSetupState::NeedsSignIn
            || status.state == ProviderSetupState::Problem
    })
    .await;
    let claude_root = fixture.providers_root.join("claude");
    let staging_count = std::fs::read_dir(&claude_root).map_or(0, |entries| {
        entries
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(".staging-"))
            .count()
    });
    assert_eq!(staging_count, 0, "no leftover staging dirs");
    assert!(claude_root.join("1.0.0").is_dir());
    let version_dirs = std::fs::read_dir(&claude_root).map_or(0, |entries| {
        entries
            .filter_map(Result::ok)
            .filter(|entry| {
                entry.file_type().is_ok_and(|ty| ty.is_dir())
                    && !entry.file_name().to_string_lossy().starts_with('.')
            })
            .count()
    });
    assert_eq!(version_dirs, 1, "only one version directory");
}
