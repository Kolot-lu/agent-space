//! Provider setup service: state mapping, chosen binary and API keys.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

pub(crate) use kas_app::testing::{
    FakeArtifactFetcher, FakeConnector, FakeFetchScript, FakeInstallPlanner, FakeProviderAuth,
    FakeSettingsRepo, FakeSignInScript, InMemorySecretStore, RecordingEventBus, RecordingUrlOpener,
    ScriptedProviderSetup, sample_plan,
};
pub(crate) use kas_app::{
    AccountLabel, AppError, AppEvent, AuthMethod, BinarySource, InstallPlan, ProviderAuthPorts,
    ProviderSetupService, ProviderSetupState, SecretStore, SettingsRepo, SetupFix, SetupProblem,
    SignInProgress,
};
pub(crate) use kas_domain::{ProviderId, SecretKey, SecretValue};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

pub(crate) fn provider(id: &str) -> ProviderId {
    ProviderId::new(id).expect("provider")
}

pub(crate) struct Fixture {
    pub(crate) service: ProviderSetupService,
    pub(crate) setup: Arc<ScriptedProviderSetup>,
    pub(crate) secrets: Arc<InMemorySecretStore>,
    pub(crate) settings: Arc<FakeSettingsRepo>,
    pub(crate) bus: Arc<RecordingEventBus>,
    pub(crate) planner: Arc<FakeInstallPlanner>,
    pub(crate) fetcher: Arc<FakeArtifactFetcher>,
    pub(crate) auth: Arc<FakeProviderAuth>,
    pub(crate) opener: Arc<RecordingUrlOpener>,
    pub(crate) providers_root: PathBuf,
    pub(crate) _temp: tempfile::TempDir,
}

pub(crate) fn fixture() -> Fixture {
    fixture_with(|secrets| secrets as Arc<dyn SecretStore>)
}

/// Like [`fixture`], with the service's secret store built around the in-memory one.
pub(crate) fn fixture_with(
    wrap: impl FnOnce(Arc<InMemorySecretStore>) -> Arc<dyn SecretStore>,
) -> Fixture {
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
    let auth = Arc::new(FakeProviderAuth::new());
    let opener = Arc::new(RecordingUrlOpener::new());
    let temp = tempfile::tempdir().expect("temp");
    let providers_root = temp.path().join("providers");
    let service = ProviderSetupService::new(
        connector,
        Arc::clone(&setup) as Arc<dyn kas_app::ProviderSetup>,
        wrap(Arc::clone(&secrets)),
        Arc::clone(&settings) as Arc<dyn kas_app::SettingsRepo>,
        Arc::clone(&bus) as Arc<dyn kas_app::EventBus>,
        kas_app::ProviderInstallPorts {
            planner: Arc::clone(&planner) as Arc<dyn kas_app::InstallPlanner>,
            fetcher: Arc::clone(&fetcher) as Arc<dyn kas_app::ArtifactFetcher>,
            providers_root: providers_root.clone(),
        },
    )
    .with_auth(ProviderAuthPorts::new(
        Arc::clone(&auth) as Arc<dyn kas_app::ProviderAuth>,
        Arc::clone(&opener) as Arc<dyn kas_app::UrlOpener>,
    ))
    .with_sign_in_timing(Duration::from_millis(20), Duration::from_millis(400));
    Fixture {
        service,
        setup,
        secrets,
        settings,
        bus,
        planner,
        fetcher,
        auth,
        opener,
        providers_root,
        _temp: temp,
    }
}

pub(crate) async fn choose_binary(fixture: &Fixture, id: &ProviderId) -> PathBuf {
    let path = PathBuf::from(format!("/opt/kas/{id}"));
    fixture
        .setup
        .set_found(vec![(path.clone(), BinarySource::UserInstall)]);
    fixture
        .service
        .use_binary(id, path.clone())
        .await
        .expect("use");
    path
}

pub(crate) fn sample_account() -> AccountLabel {
    AccountLabel {
        email: Some("user@example.com".into()),
        plan: Some("pro".into()),
    }
}

pub(crate) fn arm_slow_install(fixture: &Fixture, claude: &ProviderId, delay_ms: u64) {
    fixture
        .planner
        .set_plan(sample_plan(claude.clone(), "slow", "claude"));
    fixture.fetcher.set_script(FakeFetchScript {
        delay: Some(Duration::from_millis(delay_ms)),
        ..FakeFetchScript::default()
    });
}

pub(crate) async fn claude_ready_for_sign_in(fixture: &Fixture) -> ProviderId {
    let claude = provider("claude");
    let _ = choose_binary(fixture, &claude).await;
    claude
}

pub(crate) async fn wait_until(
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

#[path = "provider_setup/api_key.rs"]
mod api_key;
#[path = "provider_setup/concurrency.rs"]
mod concurrency;
#[path = "provider_setup/fix_kind.rs"]
mod fix_kind;
#[path = "provider_setup/install.rs"]
mod install;
#[path = "provider_setup/sign_in.rs"]
mod sign_in;
#[path = "provider_setup/state.rs"]
mod state;
#[path = "provider_setup/update.rs"]
mod update;
#[path = "provider_setup/vault_locked.rs"]
mod vault_locked;
