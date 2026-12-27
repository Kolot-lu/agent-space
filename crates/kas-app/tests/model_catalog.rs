//! [`ModelCatalogService`] behaviour with fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "model_catalog/retry.rs"]
mod retry;

use kas_app::testing::{
    FakeConnector, FakeModelCatalogRepo, FakeModelDiscovery, FakeSettingsRepo, FixedClock,
    InMemorySecretStore, RecordingEventBus, ScriptedProviderSetup,
};
use kas_app::{
    AppError, AppEvent, EventBus, ModelCatalogRepo, ModelCatalogService, ModelCatalogSource,
    ModelOption, ProviderInstallPorts, ProviderSetupService, SecretStore, SettingsRepo,
};
use kas_domain::{ModelId, ProviderId, SecretKey, SecretValue};
use std::path::PathBuf;
use std::sync::Arc;
use time::{Duration, OffsetDateTime};

struct Fixture {
    service: ModelCatalogService,
    setup: Arc<ProviderSetupService>,
    repo: Arc<FakeModelCatalogRepo>,
    discovery: Arc<FakeModelDiscovery>,
    bus: Arc<RecordingEventBus>,
    clock: Arc<FixedClock>,
    settings: Arc<FakeSettingsRepo>,
    secrets: Arc<InMemorySecretStore>,
    setup_probe: Arc<ScriptedProviderSetup>,
}

fn fixture() -> Fixture {
    let connector = Arc::new(FakeConnector::new());
    let provider = ProviderId::new("claude").expect("id");
    connector.register_provider(provider.clone(), true);
    connector.set_models(
        provider,
        vec![ModelOption {
            id: ModelId::new("fallback").expect("model"),
            display_name: None,
            reasoning_efforts: Vec::new(),
        }],
    );
    let repo = Arc::new(FakeModelCatalogRepo::new());
    let discovery = Arc::new(FakeModelDiscovery::new());
    let bus = Arc::new(RecordingEventBus::new());
    let clock = Arc::new(FixedClock::new(
        OffsetDateTime::UNIX_EPOCH + Duration::hours(1),
    ));
    let settings = Arc::new(FakeSettingsRepo::new());
    let secrets = Arc::new(InMemorySecretStore::new());
    let setup_probe = Arc::new(ScriptedProviderSetup::new());
    let setup = Arc::new(ProviderSetupService::new(
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::clone(&setup_probe) as Arc<dyn kas_app::ProviderSetup>,
        Arc::clone(&secrets) as Arc<dyn SecretStore>,
        Arc::clone(&settings) as Arc<dyn SettingsRepo>,
        Arc::clone(&bus) as Arc<dyn EventBus>,
        ProviderInstallPorts {
            planner: Arc::new(kas_app::testing::FakeInstallPlanner::new()),
            fetcher: Arc::new(kas_app::testing::FakeArtifactFetcher::new()),
            providers_root: PathBuf::from("/tmp/kas-test-providers"),
        },
    ));
    let service = ModelCatalogService::new(
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::clone(&repo) as Arc<dyn ModelCatalogRepo>,
        Arc::clone(&discovery) as Arc<dyn kas_app::ModelDiscovery>,
        Arc::clone(&setup),
        Arc::clone(&clock) as Arc<dyn kas_app::Clock>,
        Arc::clone(&bus) as Arc<dyn EventBus>,
    );
    Fixture {
        service,
        setup,
        repo,
        discovery,
        bus,
        clock,
        settings,
        secrets,
        setup_probe,
    }
}

async fn make_ready(fx: &Fixture) {
    let provider = ProviderId::new("claude").expect("id");
    fx.settings
        .save_provider_binary(&provider, PathBuf::from("/bin/claude").as_path())
        .await
        .expect("binary");
    fx.secrets
        .set(
            &SecretKey::provider_api_key(&provider),
            SecretValue::new("test-api-key").expect("secret"),
        )
        .expect("key");
    fx.setup_probe.set_version(Some("1.0.0".into()));
}

#[tokio::test]
async fn catalog_falls_back_when_nothing_stored() {
    let fx = fixture();
    let provider = ProviderId::new("claude").expect("id");
    let view = fx.service.catalog(&provider).await.expect("catalog");
    assert_eq!(view.source, ModelCatalogSource::Fallback);
    assert_eq!(view.models[0].id.as_str(), "fallback");
    assert!(view.discovered_at.is_none());
}

#[tokio::test]
async fn refresh_saves_and_emits() {
    let fx = fixture();
    await_ready_and_models(&fx).await;
    let provider = ProviderId::new("claude").expect("id");
    let view = fx.service.refresh(&provider).await.expect("refresh");
    assert_eq!(view.source, ModelCatalogSource::Discovered);
    assert_eq!(view.models[0].id.as_str(), "opus");
    let stored = fx
        .repo
        .load(&provider)
        .await
        .expect("load")
        .expect("stored");
    assert_eq!(stored.models[0].id.as_str(), "opus");
    let events = fx.bus.published();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, AppEvent::ProviderModelsChanged { .. }))
    );
}

#[tokio::test]
async fn refresh_not_ready_is_validation() {
    let fx = fixture();
    let provider = ProviderId::new("claude").expect("id");
    let err = fx.service.refresh(&provider).await.expect_err("not ready");
    assert!(matches!(err, AppError::Validation(msg) if msg.contains("sign in")));
}

#[tokio::test]
async fn refresh_failure_keeps_previous_list() {
    let fx = fixture();
    await_ready_and_models(&fx).await;
    let provider = ProviderId::new("claude").expect("id");
    fx.service.refresh(&provider).await.expect("first");
    fx.discovery.set_error(&provider, "boom");
    let err = fx.service.refresh(&provider).await.expect_err("fail");
    assert!(matches!(err, AppError::Provider(_)));
    let stored = fx.repo.load(&provider).await.expect("load").expect("kept");
    assert_eq!(stored.models[0].id.as_str(), "opus");
}

#[tokio::test]
async fn refresh_if_stale_rules() {
    let fx = fixture();
    await_ready_and_models(&fx).await;
    let provider = ProviderId::new("claude").expect("id");
    let first = fx
        .service
        .refresh_if_stale(&provider)
        .await
        .expect("stale missing")
        .expect("refreshed");
    assert_eq!(first.source, ModelCatalogSource::Discovered);
    assert!(
        fx.service
            .refresh_if_stale(&provider)
            .await
            .expect("fresh")
            .is_none()
    );
    fx.setup_probe.set_version(Some("2.0.0".into()));
    assert!(
        fx.service
            .refresh_if_stale(&provider)
            .await
            .expect("version")
            .is_some()
    );
    fx.clock
        .set(OffsetDateTime::UNIX_EPOCH + Duration::hours(30));
    assert!(
        fx.service
            .refresh_if_stale(&provider)
            .await
            .expect("old")
            .is_some()
    );
}

#[tokio::test]
async fn concurrent_refresh_one_discovery() {
    let (fx, provider, release) = gated_ready_fixture().await;
    let discovery = Arc::clone(&fx.discovery);
    let service = Arc::new(fx.service);
    let spawn_refresh = |service: Arc<ModelCatalogService>, provider: ProviderId| {
        tokio::spawn(async move { service.refresh(&provider).await })
    };
    let a = spawn_refresh(Arc::clone(&service), provider.clone());
    tokio::task::yield_now().await;
    let b = spawn_refresh(service, provider);
    // Both callers are waiting on the blocked discovery before it is released.
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    release.send(()).expect("release");
    let first = a.await.expect("join").expect("a");
    let second = b.await.expect("join").expect("b");
    assert_eq!(first, second);
    assert_eq!(discovery.call_count(), 1);
}

#[tokio::test]
async fn aborted_refresh_does_not_block_next() {
    let (fx, provider, release) = gated_ready_fixture().await;
    let service = Arc::new(fx.service);
    let pending = tokio::spawn({
        let service = Arc::clone(&service);
        let provider = provider.clone();
        async move { service.refresh(&provider).await }
    });
    tokio::task::yield_now().await;
    pending.abort();
    let _ = pending.await;
    release.send(()).expect("release");
    let view = tokio::time::timeout(
        std::time::Duration::from_secs(2),
        service.refresh(&provider),
    )
    .await
    .expect("second refresh timed out")
    .expect("second refresh");
    assert_eq!(view.models[0].id.as_str(), "opus");
}

async fn gated_ready_fixture() -> (Fixture, ProviderId, tokio::sync::oneshot::Sender<()>) {
    let fx = fixture();
    await_ready_and_models(&fx).await;
    let provider = ProviderId::new("claude").expect("id");
    let release = fx.discovery.block_next();
    (fx, provider, release)
}

async fn await_ready_and_models(fx: &Fixture) {
    make_ready(fx).await;
    let provider = ProviderId::new("claude").expect("id");
    let opus = ModelOption {
        id: ModelId::new("opus").expect("model"),
        display_name: Some(String::from("Opus")),
        reasoning_efforts: vec![],
    };
    fx.discovery.set_models(&provider, vec![opus]);
}
