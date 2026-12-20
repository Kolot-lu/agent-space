//! Fixture wiring for changeset service tests.

use kas_app::ports::{ChangesetRepo, FeedRepo};
use kas_app::testing::{
    FakeChangesetRepo, FakeEnvFiles, InMemoryFeedRepo, RecordingEventBus, allowed_connector,
    autonomy_with_notes, deps_with_connector, load_settings, memory_and_rules, save_named_agent,
    secrets_service, two_named_projects, write_bare_git_dir,
};
use kas_app::{
    ChangesetService, ChangesetTargets, Deps, RulesService, SecretsService, build_agent_graph,
};
use kas_domain::{
    AgentId, AgentKind, ChangeAuthor, ChangeKind, ProjectId, RoleName, SecretEnv, SecretImportItem,
    SecretName,
};
use std::sync::Arc;

const ENV_FILE: &str = "imported.env";

pub(crate) struct Fx {
    pub bus: Arc<RecordingEventBus>,
    pub feed: Arc<InMemoryFeedRepo>,
    pub files: Arc<FakeEnvFiles>,
    pub settings: Arc<kas_app::SettingsService>,
    pub rules: Arc<RulesService>,
    pub autonomy: Arc<kas_app::AutonomyService>,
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
    let (project, other) =
        two_named_projects(&deps, "ChangeA", "ChangeB", git.path(), other_git.path()).await;
    let repo = project.repos().first().expect("repo").clone();
    let agent = save_named_agent(&deps, project.id(), "lead", AgentKind::Coordinator).await;
    let feed = Arc::new(InMemoryFeedRepo::new());
    let files = Arc::new(FakeEnvFiles::new());
    let settings = load_settings(&connector, &bus).await;
    let (memory, rules, _) = memory_and_rules(&deps);
    let secrets = secrets_service(&deps, &files);
    let autonomy = autonomy_with_notes(&deps, &feed);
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
