//! Provider setup service: state mapping, chosen binary and API keys.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_app::testing::{
    FakeArtifactFetcher, FakeConnector, FakeFetchScript, FakeInstallPlanner, FakeSettingsRepo,
    InMemorySecretStore, RecordingEventBus, ScriptedProviderSetup, sample_plan,
};
use kas_app::{
    AccountLabel, AppError, AppEvent, AuthMethod, BinarySource, ProviderSetupService,
    ProviderSetupState, SecretStore, SettingsRepo,
};
use kas_domain::{ProviderId, SecretKey, SecretValue};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

fn provider(id: &str) -> ProviderId {
    ProviderId::new(id).expect("provider")
}

struct Fixture {
    service: ProviderSetupService,
    setup: Arc<ScriptedProviderSetup>,
    secrets: Arc<InMemorySecretStore>,
    settings: Arc<FakeSettingsRepo>,
    bus: Arc<RecordingEventBus>,
    planner: Arc<FakeInstallPlanner>,
    fetcher: Arc<FakeArtifactFetcher>,
    providers_root: PathBuf,
    _temp: tempfile::TempDir,
}

fn fixture() -> Fixture {
    let connector = Arc::new(FakeConnector::new());
    connector.register_provider(provider("claude"), true);
    connector.register_provider(provider("cursor"), true);
    connector
        .register_planned("codex", "Codex CLI")
        .expect("planned");
    let setup = Arc::new(ScriptedProviderSetup::new());
    let secrets = Arc::new(InMemorySecretStore::new());
    let settings = Arc::new(FakeSettingsRepo::new());
    let bus = Arc::new(RecordingEventBus::new());
    let planner = Arc::new(FakeInstallPlanner::new());
    let fetcher = Arc::new(FakeArtifactFetcher::new());
    let temp = tempfile::tempdir().expect("temp");
    let providers_root = temp.path().join("providers");
    let service = ProviderSetupService::new(
        connector,
        Arc::clone(&setup) as Arc<dyn kas_app::ProviderSetup>,
        Arc::clone(&secrets) as Arc<dyn SecretStore>,
        Arc::clone(&settings) as Arc<dyn kas_app::SettingsRepo>,
        Arc::clone(&bus) as Arc<dyn kas_app::EventBus>,
        kas_app::ProviderInstallPorts {
            planner: Arc::clone(&planner) as Arc<dyn kas_app::InstallPlanner>,
            fetcher: Arc::clone(&fetcher) as Arc<dyn kas_app::ArtifactFetcher>,
            providers_root: providers_root.clone(),
        },
    );
    Fixture {
        service,
        setup,
        secrets,
        settings,
        bus,
        planner,
        fetcher,
        providers_root,
        _temp: temp,
    }
}

#[tokio::test]
async fn state_mapping_table() {
    let fixture = fixture();
    let claude = provider("claude");
    let status = fixture.service.status(&claude).await.expect("status");
    assert_eq!(status.state, ProviderSetupState::NotInstalled);
    assert_eq!(status.found, Vec::new());
    assert!(status.binary.is_none());

    let path = PathBuf::from("/opt/kas/claude");
    fixture
        .setup
        .set_found(vec![(path.clone(), BinarySource::UserInstall)]);
    let found = fixture.service.status(&claude).await.expect("found");
    assert_eq!(found.state, ProviderSetupState::Found);
    assert_eq!(found.found, vec![(path.clone(), BinarySource::UserInstall)]);
    assert!(found.binary.is_none());

    let chosen = fixture
        .service
        .use_binary(&claude, path.clone())
        .await
        .expect("use");
    assert_eq!(chosen.state, ProviderSetupState::NeedsSignIn);
    assert_eq!(
        chosen.binary,
        Some((path.clone(), BinarySource::UserInstall))
    );
    assert_eq!(chosen.found, Vec::new());
    let stored = fixture
        .settings
        .provider_binary(&claude)
        .await
        .expect("stored");
    assert_eq!(stored.as_deref(), Some(path.as_path()));

    fixture.setup.set_logged_in(
        true,
        Some(AccountLabel {
            email: Some("user@example.com".into()),
            plan: Some("pro".into()),
        }),
    );
    fixture.setup.set_version(Some("1.2.3".into()));
    let ready = fixture.service.status(&claude).await.expect("ready");
    assert_eq!(ready.state, ProviderSetupState::Ready);
    assert_eq!(ready.auth, Some(AuthMethod::Subscription));
    assert_eq!(ready.version.as_deref(), Some("1.2.3"));
    assert_eq!(
        ready
            .account
            .as_ref()
            .and_then(|account| account.email.as_deref()),
        Some("user@example.com")
    );

    fixture.setup.set_logged_in(false, None);
    fixture.setup.set_problem(Some(kas_app::SetupProblem {
        message: "could not read auth status".into(),
        fix_command: Some("claude auth status".into()),
    }));
    let problem = fixture.service.status(&claude).await.expect("problem");
    assert_eq!(problem.state, ProviderSetupState::Problem);
    assert_eq!(
        problem.problem.as_ref().map(|item| item.message.as_str()),
        Some("could not read auth status")
    );
}

#[tokio::test]
async fn api_key_set_and_clear_changes_state_without_leaking() {
    let fixture = fixture();
    let claude = provider("claude");
    let path = PathBuf::from("/opt/kas/claude");
    fixture
        .setup
        .set_found(vec![(path.clone(), BinarySource::UserInstall)]);
    fixture
        .service
        .use_binary(&claude, path)
        .await
        .expect("choose");
    let key = SecretValue::new("placeholder-api-key").expect("key");
    let ready = fixture
        .service
        .set_api_key(&claude, key)
        .await
        .expect("set");
    assert_eq!(ready.state, ProviderSetupState::Ready);
    assert_eq!(ready.auth, Some(AuthMethod::ApiKey));
    let rendered = format!("{ready:?}");
    assert!(!rendered.contains("placeholder-api-key"));
    let events = fixture.bus.published();
    let changed = events.iter().any(|event| {
        matches!(
            event,
            AppEvent::ProviderStateChanged { status }
                if status.state == ProviderSetupState::Ready
                    && status.auth == Some(AuthMethod::ApiKey)
        )
    });
    assert!(changed);
    let event_debug = format!("{events:?}");
    assert!(!event_debug.contains("placeholder-api-key"));
    let stored = fixture
        .secrets
        .get(&SecretKey::provider_api_key(&claude))
        .expect("get");
    assert_eq!(
        stored.as_ref().map(SecretValue::expose),
        Some("placeholder-api-key")
    );
    assert_eq!(format!("{stored:?}"), "Some(***)");

    let cleared = fixture.service.clear_api_key(&claude).await.expect("clear");
    assert_eq!(cleared.state, ProviderSetupState::NeedsSignIn);
    assert!(cleared.auth.is_none());
}

#[tokio::test]
async fn planned_provider_is_rejected() {
    let fixture = fixture();
    let err = fixture
        .service
        .status(&provider("codex"))
        .await
        .expect_err("planned");
    assert!(matches!(err, AppError::Validation(message) if message.contains("not supported yet")));
}

#[tokio::test]
async fn status_all_lists_available_providers_in_catalog_order() {
    let fixture = fixture();
    let statuses = fixture.service.status_all().await.expect("all");
    let ids: Vec<&str> = statuses
        .iter()
        .map(|status| status.provider.as_str())
        .collect();
    assert_eq!(ids, vec!["claude", "cursor"]);
}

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
    fixture
        .planner
        .set_plan(sample_plan(claude.clone(), "slow", "claude"));
    fixture.fetcher.set_script(FakeFetchScript {
        delay: Some(Duration::from_millis(400)),
        ..FakeFetchScript::default()
    });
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
async fn second_concurrent_install_is_rejected() {
    let fixture = fixture();
    let claude = provider("claude");
    fixture
        .planner
        .set_plan(sample_plan(claude.clone(), "slow", "claude"));
    fixture.fetcher.set_script(FakeFetchScript {
        delay: Some(Duration::from_millis(300)),
        ..FakeFetchScript::default()
    });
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

async fn wait_until(
    fixture: &Fixture,
    provider: &ProviderId,
    predicate: impl Fn(&kas_app::ProviderSetupStatus) -> bool,
) -> kas_app::ProviderSetupStatus {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    loop {
        let status = fixture.service.status(provider).await.expect("status");
        if predicate(&status) {
            return status;
        }
        assert!(
            tokio::time::Instant::now() <= deadline,
            "timed out waiting for status, last={status:?}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}
