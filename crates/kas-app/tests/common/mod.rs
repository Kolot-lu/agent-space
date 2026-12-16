//! Shared helpers for kas-app integration tests.

#![allow(clippy::expect_used, clippy::unwrap_used, dead_code)]

use kas_app::SettingsService;
use kas_app::testing::{FakeConnector, FakeSettingsRepo, RecordingEventBus};
use kas_domain::{
    ModelChoice, ModelDefaults, ModelId, ProjectId, ProviderId, ReasoningEffort, RoleName,
};
use std::sync::Arc;
use uuid::Uuid;

pub(crate) fn choice(provider: &str, model: &str) -> ModelChoice {
    ModelChoice {
        provider: ProviderId::new(provider).expect("provider"),
        model: ModelId::new(model).expect("model"),
        reasoning_effort: None,
    }
}

pub(crate) fn choice_with_effort(provider: &str, model: &str, effort: &str) -> ModelChoice {
    ModelChoice {
        provider: ProviderId::new(provider).expect("provider"),
        model: ModelId::new(model).expect("model"),
        reasoning_effort: Some(ReasoningEffort::new(effort).expect("effort")),
    }
}

pub(crate) fn sample_global() -> ModelDefaults {
    ModelDefaults {
        coordinator: choice("claude", "opus"),
        worker: choice("claude", "sonnet"),
    }
}

pub(crate) fn project_id(n: u128) -> ProjectId {
    ProjectId::from_uuid(Uuid::from_u128(n))
}

pub(crate) fn role(name: &str) -> RoleName {
    RoleName::new(name).expect("role")
}

/// Connector with the catalogs used by settings write-through and validation tests.
pub(crate) fn catalog_connector() -> Arc<FakeConnector> {
    let connector = Arc::new(FakeConnector::new());
    for (provider, model, efforts, mcp) in [
        ("claude", "opus", &[][..], true),
        ("claude", "sonnet", &[], true),
        ("claude", "c", &[], true),
        ("claude", "w", &[], true),
        ("claude", "project-coord", &[], true),
        ("claude", "project-worker", &[], true),
        ("claude", "role", &[], true),
        ("claude", "haiku", &[], true),
        ("cursor", "role", &[], true),
        ("cursor", "role-model", &[], true),
        ("cursor", "default[]", &[], true),
        ("cursor", "p-coord", &[], true),
        ("cursor", "p-worker", &[], true),
        ("fake", "bad", &[], true),
        ("fake", "p", &[], true),
        ("fake", "z", &[], true),
        ("fake", "a", &[], true),
        ("fake", "agent-model", &[], true),
        ("fake", "stored-coord", &[], true),
        ("fake", "stored-worker", &[], true),
        ("fake", "reasoner", &["low", "high"], true),
        ("no-mcp", "plain", &[], false),
    ] {
        connector
            .allow_model(provider, model, efforts, mcp)
            .expect("catalog");
    }
    connector
}

pub(crate) async fn load(repo: Arc<FakeSettingsRepo>, global: ModelDefaults) -> SettingsService {
    load_with_bus(repo, global, Arc::new(RecordingEventBus::new())).await
}

pub(crate) async fn load_with_bus(
    repo: Arc<FakeSettingsRepo>,
    global: ModelDefaults,
    bus: Arc<RecordingEventBus>,
) -> SettingsService {
    SettingsService::load(
        repo,
        catalog_connector(),
        bus as Arc<dyn kas_app::EventBus>,
        global,
    )
    .await
    .expect("load")
}

pub(crate) async fn loaded_empty() -> (Arc<FakeSettingsRepo>, SettingsService) {
    let repo = Arc::new(FakeSettingsRepo::new());
    let service = load(Arc::clone(&repo), sample_global()).await;
    (repo, service)
}
