//! Shared builders for settings and onboarding service tests.

#![allow(clippy::expect_used, clippy::missing_panics_doc)]

use crate::ports::{
    AgentConnector, AutonomyRepo, FeedRepo, MemoryRepo, RepoFiles, RuleRepo, SecretStore,
    SkillFiles, ToolingRepo,
};
use crate::testing::{
    FakeConnector, FakeRepoFiles, FakeRuleRepo, FakeSecretRepo, FakeSettingsRepo, FakeSkillFiles,
    FakeToolingRepo, InMemoryAutonomyRepo, InMemoryFeedRepo, InMemorySecretStore, MemoryFakes,
    RecordingDeliverer, RecordingEventBus, monogram_new_project, rejecting_memory_deps,
    sample_model,
};
use crate::{
    AutonomyService, Deps, EventBus, MessageDeliverer, ProjectService, RulesService,
    SecretsService, SettingsService, ToolingService, services::MemoryService,
};
use kas_domain::{ModelDefaults, Project};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Connector that accepts the sample Claude/opus model.
#[must_use]
pub fn allowed_connector() -> Arc<FakeConnector> {
    let connector = Arc::new(FakeConnector::new());
    connector
        .allow_model("claude", "opus", &[], true)
        .expect("model");
    connector
}

/// In-memory deps whose connector is `connector`.
#[must_use]
pub fn deps_with_connector(bus: &Arc<RecordingEventBus>, connector: &Arc<FakeConnector>) -> Deps {
    let mut deps = rejecting_memory_deps(Arc::clone(bus) as Arc<dyn EventBus>);
    deps.connector = Arc::clone(connector) as Arc<dyn AgentConnector>;
    deps
}

/// Creates two projects rooted at `root` and `other_root`.
pub async fn two_named_projects(
    deps: &Deps,
    first: &str,
    second: &str,
    root: &Path,
    other_root: &Path,
) -> (Project, Project) {
    let projects = ProjectService::new(deps.clone());
    let project = projects
        .create(monogram_new_project(first, root.to_path_buf()))
        .await
        .expect("project");
    let other = projects
        .create(monogram_new_project(second, other_root.to_path_buf()))
        .await
        .expect("other");
    (project, other)
}

/// Memory and rules services sharing one fake bundle.
#[must_use]
pub fn memory_and_rules(deps: &Deps) -> (Arc<MemoryService>, Arc<RulesService>, MemoryFakes) {
    let fakes = MemoryFakes::new();
    let memory = Arc::new(MemoryService::new(deps.clone(), fakes.deps()));
    let rules = Arc::new(RulesService::new(
        deps.clone(),
        fakes.deps(),
        Arc::new(FakeRuleRepo::new(
            Arc::clone(&fakes.records) as Arc<dyn MemoryRepo>
        )) as Arc<dyn RuleRepo>,
    ));
    (memory, rules, fakes)
}

/// Tooling service over in-memory servers, scripted repo files and the given secrets service.
#[must_use]
pub fn tooling_service(
    deps: &Deps,
    secrets: SecretsService,
    files: &Arc<FakeRepoFiles>,
    repo: &Arc<FakeToolingRepo>,
) -> ToolingService {
    tooling_service_at(deps, secrets, files, repo, std::env::temp_dir())
}

/// Tooling service over the given fakes, fake skill files and a temp data dir.
#[must_use]
pub fn tooling_on_fakes(
    deps: Deps,
    repo: Arc<dyn ToolingRepo>,
    files: Arc<dyn RepoFiles>,
    secrets: Arc<SecretsService>,
) -> ToolingService {
    ToolingService::new(
        deps,
        repo,
        files,
        secrets,
        Arc::new(FakeSkillFiles::new()) as Arc<dyn SkillFiles>,
        std::env::temp_dir(),
    )
}

/// Tooling service whose global skill library lives under `data_dir`.
#[must_use]
pub fn tooling_service_at(
    deps: &Deps,
    secrets: SecretsService,
    files: &Arc<FakeRepoFiles>,
    repo: &Arc<FakeToolingRepo>,
    data_dir: PathBuf,
) -> ToolingService {
    ToolingService::new(
        deps.clone(),
        Arc::clone(repo) as Arc<dyn ToolingRepo>,
        Arc::clone(files) as Arc<dyn RepoFiles>,
        Arc::new(secrets),
        Arc::new(FakeSkillFiles::new()) as Arc<dyn SkillFiles>,
        data_dir,
    )
}

/// Secrets service over in-memory metadata and vault.
#[must_use]
pub fn secrets_service(deps: &Deps) -> SecretsService {
    secrets_service_with_vault(deps).0
}

/// Secrets service plus the in-memory vault behind it.
#[must_use]
pub fn secrets_service_with_vault(deps: &Deps) -> (SecretsService, Arc<InMemorySecretStore>) {
    let vault = Arc::new(InMemorySecretStore::new());
    let service = SecretsService::new(
        deps.clone(),
        Arc::new(FakeSecretRepo::new()),
        Arc::clone(&vault) as Arc<dyn SecretStore>,
    );
    (service, vault)
}

/// Autonomy service with a caller-supplied inbox deliverer.
#[must_use]
pub fn autonomy_service(
    deps: &Deps,
    feed: &Arc<InMemoryFeedRepo>,
    notes: Arc<dyn MessageDeliverer>,
) -> Arc<AutonomyService> {
    AutonomyService::new(
        deps.clone(),
        Arc::new(InMemoryAutonomyRepo::new()) as Arc<dyn AutonomyRepo>,
        Arc::clone(feed) as Arc<dyn FeedRepo>,
        notes,
    )
}

/// Autonomy service with a throwaway recording deliverer.
#[must_use]
pub fn autonomy_with_notes(deps: &Deps, feed: &Arc<InMemoryFeedRepo>) -> Arc<AutonomyService> {
    autonomy_service(
        deps,
        feed,
        Arc::new(RecordingDeliverer::new()) as Arc<dyn MessageDeliverer>,
    )
}

/// Settings cache loaded from an empty in-memory repo.
pub async fn load_settings(
    connector: &Arc<FakeConnector>,
    bus: &Arc<RecordingEventBus>,
) -> Arc<SettingsService> {
    let choice = sample_model();
    Arc::new(
        SettingsService::load(
            Arc::new(FakeSettingsRepo::new()),
            Arc::clone(connector) as Arc<dyn AgentConnector>,
            Arc::clone(bus) as Arc<dyn EventBus>,
            ModelDefaults {
                coordinator: choice.clone(),
                worker: choice,
            },
        )
        .await
        .expect("settings"),
    )
}
