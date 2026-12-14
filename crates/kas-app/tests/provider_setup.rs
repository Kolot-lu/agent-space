//! Provider setup service: state mapping, chosen binary and API keys.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::testing::{
    FakeConnector, FakeSettingsRepo, InMemorySecretStore, RecordingEventBus, ScriptedProviderSetup,
};
use kas_app::{
    AccountLabel, AppError, AppEvent, AuthMethod, BinarySource, ProviderSetupService,
    ProviderSetupState, SecretStore, SettingsRepo,
};
use kas_domain::{ProviderId, SecretKey, SecretValue};
use std::path::PathBuf;
use std::sync::Arc;

fn provider(id: &str) -> ProviderId {
    ProviderId::new(id).expect("provider")
}

struct Fixture {
    service: ProviderSetupService,
    setup: Arc<ScriptedProviderSetup>,
    secrets: Arc<InMemorySecretStore>,
    settings: Arc<FakeSettingsRepo>,
    bus: Arc<RecordingEventBus>,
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
    let service = ProviderSetupService::new(
        connector,
        Arc::clone(&setup) as Arc<dyn kas_app::ProviderSetup>,
        Arc::clone(&secrets) as Arc<dyn SecretStore>,
        Arc::clone(&settings) as Arc<dyn kas_app::SettingsRepo>,
        Arc::clone(&bus) as Arc<dyn kas_app::EventBus>,
    );
    Fixture {
        service,
        setup,
        secrets,
        settings,
        bus,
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
