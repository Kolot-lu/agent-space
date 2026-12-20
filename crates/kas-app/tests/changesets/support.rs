//! Fixture wiring for changeset service tests.

use kas_app::ports::{AutonomyRepo, ChangesetRepo, FeedRepo, MemoryRepo, RuleRepo, SecretStore};
use kas_app::testing::{
    FakeChangesetRepo, FakeConnector, FakeEnvFiles, FakeRuleRepo, FakeSecretRepo, FakeSettingsRepo,
    InMemoryAutonomyRepo, InMemoryFeedRepo, InMemorySecretStore, MemoryFakes, RecordingDeliverer,
    RecordingEventBus, monogram_new_project, sample_model, save_named_agent, write_bare_git_dir,
};
use kas_app::{
    AgentConnector, AutonomyService, ChangesetService, ChangesetTargets, Deps, EventBus,
    MessageDeliverer, ProjectService, RulesService, SecretsService, SettingsService,
    build_agent_graph, services::MemoryService,
};
use kas_domain::{
    AgentId, AgentKind, ChangeAuthor, ChangeKind, ModelDefaults, Project, ProjectId, RoleName,
    SecretEnv, SecretImportItem, SecretName,
};
use std::sync::Arc;

const ENV_FILE: &str = "imported.env";

pub(crate) struct Fx {
    pub bus: Arc<RecordingEventBus>,
    pub feed: Arc<InMemoryFeedRepo>,
    pub files: Arc<FakeEnvFiles>,
    pub settings: Arc<SettingsService>,
    pub rules: Arc<RulesService>,
    pub autonomy: Arc<AutonomyService>,
    pub secrets: SecretsService,
    pub service: Arc<ChangesetService>,
    pub deps: Deps,
    pub project: ProjectId,
    pub other: ProjectId,
    pub repo: kas_domain::RepoId,
    pub repo_path: std::path::PathBuf,
    pub agent: AgentId,
    pub _git: tempfile::TempDir,
    pub _other_git: tempfile::TempDir,
}

pub(crate) async fn fixture() -> Fx {
    let git = git_dir();
    let other_git = git_dir();
    let bus = Arc::new(RecordingEventBus::new());
    let connector = allowed_connector();
    let deps = deps_with_connector(&bus, &connector);
    let (project, other) = two_projects(&deps, git.path(), other_git.path()).await;
    let repo = project.repos().first().expect("repo").clone();
    let agent = save_named_agent(&deps, project.id(), "lead", AgentKind::Coordinator).await;
    let feed = Arc::new(InMemoryFeedRepo::new());
    let files = Arc::new(FakeEnvFiles::new());
    let settings = load_settings(&connector, &bus).await;
    let (memory, rules) = memory_and_rules(&deps);
    let secrets = secrets_service(&deps, &files);
    let autonomy = autonomy_service(&deps, &feed);
    let (agents, _) = build_agent_graph(deps.clone());
    let stored = deps.clone();
    let service = ChangesetService::new(
        deps,
        Arc::new(FakeChangesetRepo::new()) as Arc<dyn ChangesetRepo>,
        Arc::clone(&feed) as Arc<dyn FeedRepo>,
        ChangesetTargets {
            settings: Arc::clone(&settings),
            rules: Arc::clone(&rules),
            memory,
            secrets: Arc::new(secrets.clone()),
            autonomy: Arc::clone(&autonomy),
            agents,
        },
    );
    Fx {
        bus,
        feed,
        files,
        settings,
        rules,
        autonomy,
        secrets,
        service,
        deps: stored,
        project: project.id(),
        other: other.id(),
        repo: repo.id(),
        repo_path: repo.path().to_path_buf(),
        agent,
        _git: git,
        _other_git: other_git,
    }
}

fn git_dir() -> tempfile::TempDir {
    let git = tempfile::tempdir().expect("git");
    write_bare_git_dir(git.path(), "main");
    git
}

fn allowed_connector() -> Arc<FakeConnector> {
    let connector = Arc::new(FakeConnector::new());
    connector
        .allow_model("claude", "opus", &[], true)
        .expect("model");
    connector
}

fn deps_with_connector(
    bus: &Arc<RecordingEventBus>,
    connector: &Arc<FakeConnector>,
) -> kas_app::Deps {
    let mut deps = kas_app::testing::rejecting_memory_deps(Arc::clone(bus) as Arc<dyn EventBus>);
    deps.connector = Arc::clone(connector) as Arc<dyn AgentConnector>;
    deps
}

async fn two_projects(
    deps: &kas_app::Deps,
    root: &std::path::Path,
    other_root: &std::path::Path,
) -> (Project, Project) {
    let projects = ProjectService::new(deps.clone());
    let project = projects
        .create(monogram_new_project("ChangeA", root.to_path_buf()))
        .await
        .expect("project");
    let other = projects
        .create(monogram_new_project("ChangeB", other_root.to_path_buf()))
        .await
        .expect("other");
    (project, other)
}

fn memory_and_rules(deps: &kas_app::Deps) -> (Arc<MemoryService>, Arc<RulesService>) {
    let fakes = MemoryFakes::new();
    let memory = Arc::new(MemoryService::new(deps.clone(), fakes.deps()));
    let rules = Arc::new(RulesService::new(
        deps.clone(),
        fakes.deps(),
        Arc::new(FakeRuleRepo::new(
            Arc::clone(&fakes.records) as Arc<dyn MemoryRepo>
        )) as Arc<dyn RuleRepo>,
    ));
    (memory, rules)
}

fn secrets_service(deps: &kas_app::Deps, files: &Arc<FakeEnvFiles>) -> SecretsService {
    let store: Arc<dyn SecretStore> = Arc::new(InMemorySecretStore::new());
    SecretsService::new(
        deps.clone(),
        Arc::new(FakeSecretRepo::new()),
        Arc::clone(files) as Arc<dyn kas_app::ports::EnvFiles>,
        store,
    )
}

fn autonomy_service(deps: &kas_app::Deps, feed: &Arc<InMemoryFeedRepo>) -> Arc<AutonomyService> {
    let repo: Arc<dyn AutonomyRepo> = Arc::new(InMemoryAutonomyRepo::new());
    let notes: Arc<dyn MessageDeliverer> = Arc::new(RecordingDeliverer::new());
    AutonomyService::new(
        deps.clone(),
        repo,
        Arc::clone(feed) as Arc<dyn FeedRepo>,
        notes,
    )
}

async fn load_settings(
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

pub(crate) fn role() -> RoleName {
    RoleName::new("core").expect("role")
}

pub(crate) fn plant_env(fx: &Fx) {
    fx.files
        .put(&fx.repo_path, ENV_FILE, "API_KEY=secret-value\n", false);
}

pub(crate) fn import_kind(fx: &Fx) -> ChangeKind {
    ChangeKind::ImportSecrets {
        repo: fx.repo,
        relative: ENV_FILE.into(),
        env: SecretEnv::default_env(),
        items: vec![SecretImportItem {
            name: SecretName::new("API_KEY").expect("name"),
            description: "vault token".into(),
        }],
        delete_source: false,
    }
}

pub(crate) async fn propose(
    fx: &Fx,
    author: ChangeAuthor,
    reason: &str,
    kinds: Vec<ChangeKind>,
) -> kas_domain::Changeset {
    fx.service
        .propose(fx.project, author, reason.to_owned(), kinds)
        .await
        .expect("propose")
}

pub(crate) fn agent_author(fx: &Fx) -> ChangeAuthor {
    ChangeAuthor::Agent { agent: fx.agent }
}

pub(crate) async fn feed_len(fx: &Fx) -> usize {
    fx.feed
        .list(fx.project, None, 50)
        .await
        .expect("feed")
        .len()
}
