//! Multi-repo spawn helpers and worktree checkout tests.

use super::*;
use kas_app::testing::{FakeFolderScanner, mark_bare_git_committed};
use kas_app::{DetectedRepo, FolderScan};
use kas_domain::{AgentWorkspace, IsolationMode, Repo, RepoId, RepoName};
use std::sync::Arc;
use uuid::Uuid;

pub(super) struct TwoRepos {
    _backend: tempfile::TempDir,
    _frontend: tempfile::TempDir,
    pub(super) project: kas_domain::Project,
    pub(super) backend: RepoId,
    pub(super) frontend: RepoId,
    scanner: Arc<FakeFolderScanner>,
    frontend_commits: bool,
}

impl TwoRepos {
    pub(super) fn rescript(&self) {
        self.scanner.script_ok(FolderScan {
            root: self.project.root().to_path_buf(),
            root_is_repo: true,
            repos: self
                .project
                .repos()
                .iter()
                .map(|repo| DetectedRepo {
                    path: repo.path().to_path_buf(),
                    default_branch: Some(repo.default_branch().to_owned()),
                    has_commits: repo.id() != self.frontend || self.frontend_commits,
                    remote: None,
                })
                .collect(),
            has_other_files: false,
        });
    }
}

pub(super) async fn two_repo_project(fx: &mut Fixture, frontend_commits: bool) -> TwoRepos {
    let backend = make_git_dir();
    mark_bare_git_committed(backend.path(), "main");
    let frontend = tempfile::tempdir().unwrap();
    write_bare_git_dir(frontend.path(), "main");
    if frontend_commits {
        mark_bare_git_committed(frontend.path(), "main");
    }
    let projects = ProjectService::new(fx.deps.clone());
    let created = projects
        .create(monogram_new_project("Demo", backend.path().to_path_buf()))
        .await
        .unwrap();
    let mut stored = fx.deps.projects.get(created.id()).await.unwrap().unwrap();
    let frontend_id = RepoId::from_uuid(Uuid::from_u128(42));
    let backend_id = stored.primary_repo().unwrap().id();
    let mut repos = stored.repos().to_vec();
    repos[0].set_roles(vec![RoleName::new("core").unwrap()]);
    repos.push(
        Repo::new(
            frontend_id,
            stored.id(),
            RepoName::new("frontend").unwrap(),
            frontend.path().to_path_buf(),
            "main".into(),
            None,
            vec![RoleName::new("core").unwrap()],
        )
        .unwrap(),
    );
    stored.set_repos(repos).unwrap();
    fx.deps.projects.save(&stored).await.unwrap();
    let scanner = Arc::new(FakeFolderScanner::new());
    fx.deps.folder_scanner = Arc::clone(&scanner) as Arc<dyn kas_app::FolderScanner>;
    let mut fixture = TwoRepos {
        _backend: backend,
        _frontend: frontend,
        project: fx.deps.projects.get(created.id()).await.unwrap().unwrap(),
        backend: backend_id,
        frontend: frontend_id,
        scanner,
        frontend_commits,
    };
    fixture.rescript();
    fixture.project = projects
        .set_isolation(created.id(), IsolationMode::Worktrees)
        .await
        .unwrap();
    fixture.rescript();
    fixture
}

pub(super) async fn spawn_core(
    fx: &Fixture,
    project: kas_domain::ProjectId,
) -> (AgentService, Agent) {
    spawn_worker(fx, project, PermissionMode::Manual).await
}

#[tokio::test]
async fn spawn_two_repos_sets_cwd_and_extra_dirs() {
    let mut fx = fixture();
    let repos = two_repo_project(&mut fx, true).await;
    let (_service, agent) = spawn_core(&fx, repos.project.id()).await;
    assert_eq!(fx.workspace.created().len(), 2);
    let workspace = agent.workspace().unwrap();
    assert!(matches!(
        workspace,
        AgentWorkspace::Worktree { repo, others, .. }
            if *repo == repos.backend && others.len() == 1 && others[0].repo == repos.frontend
    ));
    let launch = fx
        .connector
        .launches()
        .into_iter()
        .find(|item| item.agent_id == agent.id())
        .unwrap();
    assert_eq!(launch.cwd, workspace.cwd());
    assert_eq!(launch.extra_dirs.len(), 1);
    assert_eq!(
        launch.extra_dirs[0],
        workspace.checkout_of(repos.frontend).unwrap()
    );
}

#[tokio::test]
async fn spawn_skips_repo_without_commits_and_warns() {
    let mut fx = fixture();
    let repos = two_repo_project(&mut fx, false).await;
    let (service, agent) = spawn_core(&fx, repos.project.id()).await;
    assert_eq!(fx.workspace.created().len(), 1);
    assert!(matches!(
        agent.workspace(),
        Some(AgentWorkspace::Worktree { repo, others, .. })
            if *repo == repos.backend && others.is_empty()
    ));
    let warning = service.spawn_warning(agent.id()).expect("warning");
    assert!(warning.contains("frontend"), "{warning}");
    assert!(
        service.spawn_warning(agent.id()).is_none(),
        "spawn warning must be cleared after read"
    );
}
