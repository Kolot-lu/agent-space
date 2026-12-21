//! Fixture wiring for changeset service tests.

use kas_app::ports::FeedRepo;
use kas_app::testing::{ServiceBundle, service_bundle, write_bare_git_dir};
use kas_domain::{
    AgentId, ChangeAuthor, ChangeKind, ProjectId, RoleName, SecretEnv, SecretImportItem, SecretName,
};
use std::ops::Deref;
use std::path::PathBuf;
use std::sync::Arc;

const ENV_FILE: &str = "imported.env";

pub(crate) struct Fx {
    bundle: ServiceBundle,
    pub bus: Arc<kas_app::testing::RecordingEventBus>,
    pub feed: Arc<kas_app::testing::InMemoryFeedRepo>,
    pub files: Arc<kas_app::testing::FakeEnvFiles>,
    pub settings: Arc<kas_app::SettingsService>,
    pub rules: Arc<kas_app::RulesService>,
    pub autonomy: Arc<kas_app::AutonomyService>,
    pub secrets: kas_app::SecretsService,
    pub service: Arc<kas_app::ChangesetService>,
    pub deps: kas_app::Deps,
    pub project: ProjectId,
    pub other: ProjectId,
    pub repo: kas_domain::RepoId,
    pub repo_path: PathBuf,
    pub agent: AgentId,
    _git: tempfile::TempDir,
    _other_git: tempfile::TempDir,
}

impl Deref for Fx {
    type Target = ServiceBundle;

    fn deref(&self) -> &Self::Target {
        &self.bundle
    }
}

pub(crate) async fn fixture() -> Fx {
    let git = git_dir();
    let other_git = git_dir();
    let bundle = service_bundle("ChangeA", "ChangeB", git.path(), other_git.path()).await;
    let (repo, repo_path) = bundle.first_repo();
    Fx {
        bus: Arc::clone(&bundle.bus),
        feed: Arc::clone(&bundle.feed),
        files: Arc::clone(&bundle.env_files),
        settings: Arc::clone(&bundle.settings),
        rules: Arc::clone(&bundle.rules),
        autonomy: Arc::clone(&bundle.autonomy),
        secrets: bundle.secrets.clone(),
        service: Arc::clone(&bundle.changesets),
        deps: bundle.deps.clone(),
        project: bundle.project_id(),
        other: bundle.other_id(),
        repo,
        repo_path,
        agent: bundle.agent,
        bundle,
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
