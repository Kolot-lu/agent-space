//! Shared fixtures for secrets service tests.

use kas_app::ports::SecretStore;
use kas_app::testing::{
    FakeEnvFiles, FakeSecretRepo, InMemorySecretStore, RecordingEventBus, monogram_new_project,
    rejecting_memory_deps, write_bare_git_dir,
};
use kas_app::{
    CoordinatorService, Deps, EnvImport, EnvImportItem, MailboxService, NewSecret, ProjectService,
    SecretRedaction, SecretsService, SettingsService,
};
use kas_domain::{
    ModelChoice, ModelDefaults, ModelId, Project, ProjectId, ProviderId, SecretEnv, SecretName,
    SecretScope, SecretValue,
};
use std::sync::Arc;

pub(crate) const LEAK: &str = "fake-leak-check-value";

pub(crate) struct Fx {
    pub(crate) bus: Arc<RecordingEventBus>,
    pub(crate) files: Arc<FakeEnvFiles>,
    pub(crate) store: Arc<InMemorySecretStore>,
    pub(crate) secrets: Arc<FakeSecretRepo>,
    pub(crate) service: SecretsService,
    pub(crate) deps: Deps,
    pub(crate) project: ProjectId,
    pub(crate) repo: kas_domain::RepoId,
    pub(crate) repo_path: std::path::PathBuf,
    pub(crate) _git: tempfile::TempDir,
}

fn git_and_bus() -> (tempfile::TempDir, Arc<RecordingEventBus>) {
    let git = tempfile::tempdir().expect("git");
    write_bare_git_dir(git.path(), "main");
    (git, Arc::new(RecordingEventBus::new()))
}

pub(crate) async fn fixture() -> Fx {
    let (git, bus) = git_and_bus();
    let deps = rejecting_memory_deps(Arc::clone(&bus) as Arc<dyn kas_app::EventBus>);
    let projects = ProjectService::new(deps.clone());
    let project = projects
        .create(monogram_new_project(
            "SecretsCore",
            git.path().to_path_buf(),
        ))
        .await
        .expect("project");
    let repo = project.repos().first().expect("repo").clone();
    let files = Arc::new(FakeEnvFiles::new());
    let store = Arc::new(InMemorySecretStore::new());
    let secrets = Arc::new(FakeSecretRepo::new());
    let service = SecretsService::new(
        deps.clone(),
        Arc::clone(&secrets) as Arc<dyn kas_app::SecretRepo>,
        Arc::clone(&files) as Arc<dyn kas_app::ports::EnvFiles>,
        Arc::clone(&store) as Arc<dyn SecretStore>,
    );
    Fx {
        bus,
        files,
        store,
        secrets,
        service,
        deps,
        project: project.id(),
        repo: repo.id(),
        repo_path: repo.path().to_path_buf(),
        _git: git,
    }
}

pub(crate) fn name(value: &str) -> SecretName {
    SecretName::new(value).expect("name")
}

pub(crate) fn secret_value(value: &str) -> SecretValue {
    SecretValue::new(value).expect("value")
}

pub(crate) fn new_secret(scope: SecretScope, env: &str, secret_name: &str) -> NewSecret {
    NewSecret {
        name: name(secret_name),
        description: "db".into(),
        scope,
        env: SecretEnv::new(env).expect("env"),
        roles: None,
    }
}

pub(crate) fn events_debug(bus: &RecordingEventBus) -> String {
    format!("{:?}", bus.published())
}

pub(crate) fn seed_env(fx: &Fx, relative: &str, text: &str, tracked: bool) {
    fx.files.put(&fx.repo_path, relative, text, tracked);
}

pub(crate) fn import_request(
    fx: &Fx,
    relative: &str,
    env: SecretEnv,
    secret_name: &str,
    description: &str,
    overwrite: bool,
    delete_source: bool,
) -> EnvImport {
    EnvImport {
        repo: fx.repo,
        relative: relative.into(),
        env,
        items: vec![EnvImportItem {
            name: name(secret_name),
            description: description.into(),
        }],
        overwrite,
        delete_source,
    }
}

pub(crate) struct RemoveFx {
    pub(crate) deps: Deps,
    pub(crate) bus: Arc<RecordingEventBus>,
    pub(crate) coordinator: CoordinatorService,
    pub(crate) project: Project,
    pub(crate) store: Arc<InMemorySecretStore>,
    pub(crate) secrets: Arc<SecretsService>,
    pub(crate) _git: tempfile::TempDir,
}

pub(crate) async fn remove_fixture() -> RemoveFx {
    let (git, bus) = git_and_bus();
    let connector = Arc::new(kas_app::testing::FakeConnector::new());
    connector
        .allow_model("claude", "default", &[], true)
        .expect("catalog");
    let workspace = Arc::new(kas_app::testing::FakeWorkspace::new(
        std::env::temp_dir().join("kas-app-secrets-remove"),
    ));
    let deps = kas_app::testing::memory_deps(
        bus.clone() as Arc<dyn kas_app::EventBus>,
        connector.clone() as Arc<dyn kas_app::AgentConnector>,
        workspace as Arc<dyn kas_app::Workspace>,
    );
    let (agents, mailbox) = kas_app::build_agent_graph(deps.clone());
    let choice = model();
    let defaults = ModelDefaults {
        worker: choice.clone(),
        coordinator: choice,
    };
    let settings = Arc::new(
        SettingsService::load(
            Arc::new(kas_app::testing::FakeSettingsRepo::new()),
            connector as Arc<dyn kas_app::AgentConnector>,
            bus.clone() as Arc<dyn kas_app::EventBus>,
            defaults,
        )
        .await
        .expect("settings"),
    );
    let coordinator = CoordinatorService::new(
        deps.clone(),
        agents,
        mailbox as Arc<MailboxService>,
        settings,
    );
    let projects = ProjectService::new(deps.clone());
    let project = projects
        .create(monogram_new_project(
            "SecretsRemove",
            git.path().to_path_buf(),
        ))
        .await
        .expect("project");
    let store = Arc::new(InMemorySecretStore::new());
    let secrets = Arc::new(SecretsService::new(
        deps.clone(),
        Arc::new(FakeSecretRepo::new()),
        Arc::new(FakeEnvFiles::new()),
        Arc::clone(&store) as Arc<dyn SecretStore>,
    ));
    coordinator.bind_secrets(Arc::clone(&secrets));
    RemoveFx {
        deps,
        bus,
        coordinator,
        project,
        store,
        secrets,
        _git: git,
    }
}

pub(crate) fn bind_redaction(fx: &Fx) -> Arc<SecretRedaction> {
    let redaction = SecretRedaction::new(
        Arc::clone(&fx.secrets) as Arc<dyn kas_app::SecretRepo>,
        Arc::clone(&fx.store) as Arc<dyn SecretStore>,
        Arc::clone(&fx.deps.agents),
    );
    let _ = fx.deps.redaction.set(Arc::clone(&redaction));
    redaction
}

fn model() -> ModelChoice {
    ModelChoice {
        provider: ProviderId::new("claude").expect("provider"),
        model: ModelId::new("default").expect("model"),
        reasoning_effort: None,
    }
}
