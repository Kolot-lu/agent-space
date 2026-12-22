//! Unit tests for [`ProjectService`] and [`TaskService`] on in-memory fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

pub(crate) use kas_app::ports::{DetectedRepo, FolderScan};
pub(crate) use kas_app::testing::{
    FakeFolderScanner, RecordingEventBus, monogram_new_project, rejecting_memory_deps,
    write_bare_git_dir,
};
pub(crate) use kas_app::{AppError, AppEvent, Deps, ProjectService, TaskService};
pub(crate) use kas_domain::{
    AgentId, IsolationMode, Project, ProjectIcon, ProjectId, ProjectName, Repo, RepoId, RepoName,
    RoleName, TaskCommand, TaskSpec, TaskStatus, TaskTitle,
};
use std::path::PathBuf;
use std::sync::Arc;
pub(crate) use uuid::Uuid;

pub(crate) fn test_deps(bus: Arc<RecordingEventBus>) -> Deps {
    rejecting_memory_deps(bus)
}

pub(crate) fn new_project(name: &str, root: PathBuf) -> kas_app::NewProject {
    monogram_new_project(name, root)
}

pub(crate) fn make_git_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(dir.path(), "develop");
    dir
}

pub(crate) fn detected_repo(path: PathBuf, has_commits: bool) -> DetectedRepo {
    DetectedRepo {
        path,
        default_branch: Some("main".into()),
        has_commits,
        remote: None,
    }
}

pub(crate) fn project_service() -> (Arc<RecordingEventBus>, ProjectService) {
    let bus = Arc::new(RecordingEventBus::new());
    let deps = test_deps(Arc::clone(&bus));
    (bus, ProjectService::new(deps))
}

pub(crate) fn project_service_with_root() -> (
    tempfile::TempDir,
    PathBuf,
    Arc<FakeFolderScanner>,
    ProjectService,
) {
    let bus = Arc::new(RecordingEventBus::new());
    let mut deps = test_deps(Arc::clone(&bus));
    let scanner = Arc::new(FakeFolderScanner::new());
    let root = tempfile::tempdir().expect("root");
    let root_path = std::fs::canonicalize(root.path()).unwrap();
    deps.folder_scanner = Arc::clone(&scanner) as Arc<dyn kas_app::FolderScanner>;
    (root, root_path, scanner, ProjectService::new(deps))
}

#[path = "services/project.rs"]
mod project;
#[path = "services/project_add.rs"]
mod project_add;
#[path = "services/project_repos.rs"]
mod project_repos;
#[path = "support/same_missing.rs"]
mod same_missing;
#[path = "services/task.rs"]
mod task;
#[path = "services/task_scope.rs"]
mod task_scope;
