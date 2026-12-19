use super::*;
use std::path::PathBuf;

#[tokio::test]
async fn install_reaches_needs_sign_in_with_progress_events() {
    let fixture = fixture();
    let claude = provider("claude");
    fixture
        .planner
        .set_plan(sample_plan(claude.clone(), "1.0.0", "claude"));
    let started = fixture.service.install(&claude).await.expect("install");
    assert_eq!(started.state, ProviderSetupState::Installing);
    assert!(started.install.is_some());
    let final_status = wait_until(&fixture, &claude, |status| {
        status.state == ProviderSetupState::NeedsSignIn
            || status.state == ProviderSetupState::Problem
    })
    .await;
    assert_eq!(final_status.state, ProviderSetupState::NeedsSignIn);
    assert_eq!(
        final_status.binary.as_ref().map(|(_, source)| *source),
        Some(BinarySource::AppManaged)
    );
    let events = fixture.bus.published();
    assert!(events.iter().any(|event| {
        matches!(event, AppEvent::ProviderInstallProgress { provider, .. } if provider == &claude)
    }));
    assert!(fixture.providers_root.join("claude").join("1.0.0").is_dir());
}

#[tokio::test]
async fn install_failure_sets_problem_and_removes_staging() {
    let fixture = fixture();
    let claude = provider("claude");
    fixture
        .planner
        .set_plan(sample_plan(claude.clone(), "bad", "claude"));
    fixture.fetcher.set_script(FakeFetchScript {
        fail_message: Some("boom".into()),
        ..FakeFetchScript::default()
    });
    fixture.service.install(&claude).await.expect("start");
    let status = wait_until(&fixture, &claude, |status| {
        status.state == ProviderSetupState::Problem
    })
    .await;
    assert_eq!(status.state, ProviderSetupState::Problem);
    assert!(
        status
            .problem
            .as_ref()
            .is_some_and(|problem| problem.message.contains("boom"))
    );
    assert!(!fixture.providers_root.join("claude").join("bad").exists());
    assert!(
        !fixture
            .providers_root
            .join("claude")
            .join(".staging-bad")
            .exists()
    );
}

#[tokio::test]
async fn cancel_restores_previous_state_and_cleans_staging() {
    let fixture = fixture();
    let claude = provider("claude");
    arm_slow_install(&fixture, &claude, 400);
    fixture.service.install(&claude).await.expect("start");
    let cancelled = fixture
        .service
        .cancel_install(&claude)
        .await
        .expect("cancel");
    assert_eq!(cancelled.state, ProviderSetupState::NotInstalled);
    let _ = wait_until(&fixture, &claude, |status| {
        status.state != ProviderSetupState::Installing
    })
    .await;
    assert!(
        !fixture
            .providers_root
            .join("claude")
            .join(".staging-slow")
            .exists()
    );
    let entries = std::fs::read_dir(fixture.providers_root.join("claude")).ok();
    assert!(
        entries.map_or(0, Iterator::count) == 0 || !fixture.providers_root.join("claude").exists()
    );
}

#[tokio::test]
async fn rejects_unsafe_plan_versions_without_touching_disk() {
    let fixture = fixture();
    let claude = provider("claude");
    let before = std::fs::read_dir(&fixture.providers_root).map_or(0, Iterator::count);
    for bad in ["..", "a/b", "", &"x".repeat(65)] {
        fixture
            .planner
            .set_plan(sample_plan(claude.clone(), bad, "claude"));
        let err = fixture
            .service
            .install(&claude)
            .await
            .expect_err("unsafe version");
        assert!(
            matches!(err, AppError::Validation(_)),
            "expected validation for `{bad}`, got {err:?}"
        );
        assert!(
            !fixture.providers_root.join("claude").exists(),
            "claude dir must stay absent for `{bad}`"
        );
        assert!(
            !fixture
                .providers_root
                .join("claude")
                .join(format!(".staging-{bad}"))
                .exists(),
            "staging must stay absent for `{bad}`"
        );
    }
    let after = std::fs::read_dir(&fixture.providers_root).map_or(0, Iterator::count);
    assert_eq!(before, after, "providers root must be unchanged");
}

#[tokio::test]
async fn update_replaces_old_version_dir() {
    let fixture = fixture();
    let claude = provider("claude");
    fixture
        .planner
        .set_plan(sample_plan(claude.clone(), "1.0.0", "claude"));
    fixture.service.install(&claude).await.expect("v1");
    wait_until(&fixture, &claude, |status| {
        status.state == ProviderSetupState::NeedsSignIn
    })
    .await;
    assert!(fixture.providers_root.join("claude").join("1.0.0").is_dir());
    fixture
        .planner
        .set_plan(sample_plan(claude.clone(), "2.0.0", "claude"));
    fixture.service.update(&claude).await.expect("v2");
    wait_until(&fixture, &claude, |status| {
        status.state == ProviderSetupState::NeedsSignIn
            && status
                .binary
                .as_ref()
                .is_some_and(|(path, _)| path.ends_with("2.0.0/claude"))
    })
    .await;
    assert!(!fixture.providers_root.join("claude").join("1.0.0").exists());
    assert!(fixture.providers_root.join("claude").join("2.0.0").is_dir());
}

#[tokio::test]
async fn remove_deletes_app_managed_only() {
    let fixture = fixture();
    let claude = provider("claude");
    let user_path = PathBuf::from("/opt/user/claude");
    fixture
        .setup
        .set_found(vec![(user_path.clone(), BinarySource::UserInstall)]);
    fixture
        .planner
        .set_plan(sample_plan(claude.clone(), "1.0.0", "claude"));
    fixture.service.install(&claude).await.expect("install");
    wait_until(&fixture, &claude, |status| {
        status.state == ProviderSetupState::NeedsSignIn
    })
    .await;
    let removed = fixture.service.remove(&claude).await.expect("remove");
    assert!(!fixture.providers_root.join("claude").exists());
    assert!(removed.binary.is_none());
    assert_eq!(removed.state, ProviderSetupState::Found);
    assert_eq!(removed.found, vec![(user_path, BinarySource::UserInstall)]);
}
