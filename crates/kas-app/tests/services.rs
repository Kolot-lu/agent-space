//! Unit tests for [`ProjectService`] and [`TaskService`] on in-memory fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::ports::{DetectedRepo, FolderScan};
use kas_app::testing::{
    FakeFolderScanner, RecordingEventBus, monogram_new_project, rejecting_memory_deps,
    write_bare_git_dir,
};
use kas_app::{AppError, AppEvent, Deps, ProjectService, TaskService};
use kas_domain::{
    AgentId, IsolationMode, ProjectIcon, ProjectId, RepoId, RoleName, TaskCommand, TaskSpec,
    TaskStatus, TaskTitle,
};
use std::path::PathBuf;
use std::sync::Arc;
use uuid::Uuid;

fn test_deps(bus: Arc<RecordingEventBus>) -> Deps {
    rejecting_memory_deps(bus)
}

fn new_project(name: &str, root: PathBuf) -> kas_app::NewProject {
    monogram_new_project(name, root)
}

fn make_git_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(dir.path(), "develop");
    dir
}

fn detected_repo(path: PathBuf, has_commits: bool) -> DetectedRepo {
    DetectedRepo {
        path,
        default_branch: Some("main".into()),
        has_commits,
        remote: None,
    }
}

#[tokio::test]
async fn create_plain_folder_inplace_no_repos_in_place() {
    let bus = Arc::new(RecordingEventBus::new());
    let deps = test_deps(Arc::clone(&bus));
    let projects = ProjectService::new(deps);
    let plain = tempfile::tempdir().expect("plain");
    let created = projects
        .create(new_project("Docs", plain.path().to_path_buf()))
        .await
        .expect("create");
    assert_eq!(created.repos().len(), 0);
    assert_eq!(created.isolation(), IsolationMode::InPlace);
    assert!(matches!(created.icon(), ProjectIcon::Monogram));
    assert!(matches!(
        bus.published().as_slice(),
        [AppEvent::ProjectSaved { .. }]
    ));
}

#[tokio::test]
async fn create_multi_repo_names_and_dedup() {
    let bus = Arc::new(RecordingEventBus::new());
    let mut deps = test_deps(Arc::clone(&bus));
    let scanner = Arc::new(FakeFolderScanner::new());
    let root = tempfile::tempdir().expect("root");
    let root_path = std::fs::canonicalize(root.path()).unwrap();
    let api = root_path.join("api");
    let api2 = root_path.join("other").join("api");
    std::fs::create_dir_all(&api).unwrap();
    std::fs::create_dir_all(&api2).unwrap();
    scanner.script_ok(FolderScan {
        root: root_path.clone(),
        root_is_repo: false,
        repos: vec![
            detected_repo(api, true),
            DetectedRepo {
                path: api2,
                default_branch: None,
                has_commits: false,
                remote: None,
            },
        ],
        has_other_files: true,
    });
    deps.folder_scanner = scanner;
    let projects = ProjectService::new(deps);
    let created = projects
        .create(new_project("Shop", root_path))
        .await
        .expect("create");
    let names: Vec<_> = created
        .repos()
        .iter()
        .map(|repo| repo.name().as_str())
        .collect();
    assert_eq!(names, ["api", "api-2"]);
    assert_eq!(created.repos()[1].default_branch(), "main");
}

#[tokio::test]
async fn inspect_folder_rejects_file_and_missing() {
    let bus = Arc::new(RecordingEventBus::new());
    let deps = test_deps(bus);
    let projects = ProjectService::new(deps);
    let missing = std::env::temp_dir().join(format!(
        "kas-missing-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    let err = projects
        .inspect_folder(&missing)
        .await
        .expect_err("missing");
    assert!(matches!(err, AppError::Validation(_)));

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("file.txt");
    std::fs::write(&file, b"x").unwrap();
    let err = projects.inspect_folder(&file).await.expect_err("file");
    assert!(matches!(err, AppError::Validation(_)));
}

#[tokio::test]
async fn rescan_keeps_ids_adds_and_drops() {
    let bus = Arc::new(RecordingEventBus::new());
    let mut deps = test_deps(Arc::clone(&bus));
    let scanner = Arc::new(FakeFolderScanner::new());
    let root = tempfile::tempdir().expect("root");
    let root_path = std::fs::canonicalize(root.path()).unwrap();
    let keep_path = root_path.join("keep");
    let drop_path = root_path.join("drop");
    let add_path = root_path.join("add");
    std::fs::create_dir_all(&keep_path).unwrap();
    std::fs::create_dir_all(&drop_path).unwrap();
    std::fs::create_dir_all(&add_path).unwrap();

    scanner.script_ok(FolderScan {
        root: root_path.clone(),
        root_is_repo: false,
        repos: vec![
            detected_repo(keep_path.clone(), true),
            detected_repo(drop_path.clone(), true),
        ],
        has_other_files: false,
    });
    deps.folder_scanner = Arc::clone(&scanner) as Arc<dyn kas_app::FolderScanner>;
    let projects = ProjectService::new(deps);
    let created = projects
        .create(new_project("Rescan", root_path.clone()))
        .await
        .unwrap();
    let keep_id = created
        .repos()
        .iter()
        .find(|repo| repo.path() == keep_path)
        .unwrap()
        .id();

    scanner.script_ok(FolderScan {
        root: root_path,
        root_is_repo: false,
        repos: vec![
            detected_repo(keep_path.clone(), true),
            detected_repo(add_path.clone(), true),
        ],
        has_other_files: false,
    });
    let rescanned = projects.rescan(created.id()).await.unwrap();
    assert_eq!(rescanned.repos().len(), 2);
    let kept = rescanned
        .repos()
        .iter()
        .find(|repo| repo.path() == keep_path)
        .unwrap();
    assert_eq!(kept.id(), keep_id);
    assert!(rescanned.repos().iter().any(|repo| repo.path() == add_path));
    assert!(
        rescanned
            .repos()
            .iter()
            .all(|repo| repo.path() != drop_path)
    );
}

#[tokio::test]
async fn create_on_git_dir_records_repo() {
    let bus = Arc::new(RecordingEventBus::new());
    let deps = test_deps(Arc::clone(&bus));
    let projects = ProjectService::new(deps);
    let git = make_git_dir();
    let created = projects
        .create(new_project("Demo", git.path().to_path_buf()))
        .await
        .expect("create");
    assert_eq!(created.repos().len(), 1);
    assert_eq!(created.isolation(), IsolationMode::InPlace);
}

#[tokio::test]
async fn create_rejects_duplicate_root_and_symlink() {
    let bus = Arc::new(RecordingEventBus::new());
    let deps = test_deps(Arc::clone(&bus));
    let projects = ProjectService::new(deps);
    let git = make_git_dir();
    let first = projects
        .create(new_project("Alpha", git.path().to_path_buf()))
        .await
        .expect("first create");
    let err = projects
        .create(new_project("Beta", git.path().to_path_buf()))
        .await
        .expect_err("duplicate root");
    assert!(
        matches!(
            err,
            AppError::AlreadyExists { entity: "project", ref id }
                if id.contains("Alpha")
        ),
        "unexpected error: {err:?}"
    );
    assert_eq!(first.name().as_str(), "Alpha");

    #[cfg(unix)]
    {
        let link_parent = tempfile::tempdir().expect("link parent");
        let link = link_parent.path().join("alias");
        std::os::unix::fs::symlink(git.path(), &link).expect("symlink");
        let via_link = projects
            .create(new_project("Gamma", link))
            .await
            .expect_err("symlink to existing root");
        assert!(matches!(
            via_link,
            AppError::AlreadyExists {
                entity: "project",
                ..
            }
        ));
    }
}

#[tokio::test]
async fn task_create_assign_apply_complete() {
    let bus = Arc::new(RecordingEventBus::new());
    let deps = test_deps(Arc::clone(&bus));
    let projects = ProjectService::new(deps.clone());
    let tasks = TaskService::new(deps);
    let git = make_git_dir();
    let project = projects
        .create(new_project("Demo", git.path().to_path_buf()))
        .await
        .unwrap();

    let task = tasks
        .create(
            project.id(),
            TaskTitle::new("Implement feature").unwrap(),
            TaskSpec::default(),
            RoleName::new("core").unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(task.status(), &TaskStatus::Todo);

    let agent = AgentId::from_uuid(Uuid::from_u128(99));
    let with_agent = tasks.assign(task.id(), Some(agent)).await.unwrap();
    assert_eq!(with_agent.assignee(), Some(agent));

    let started = tasks.apply(task.id(), TaskCommand::Start).await.unwrap();
    assert_eq!(started.status(), &TaskStatus::InProgress);

    let reviewed = tasks
        .complete(task.id(), "ready for review".into())
        .await
        .unwrap();
    assert_eq!(reviewed.status(), &TaskStatus::Review);
    assert_eq!(reviewed.summary(), Some("ready for review"));

    let saved_tasks = bus
        .published()
        .into_iter()
        .filter(|event| matches!(event, AppEvent::TaskSaved { .. }))
        .count();
    assert_eq!(saved_tasks, 4);
}

#[tokio::test]
async fn set_isolation_worktrees_without_commits_mentions_fix() {
    let projects = ProjectService::new(test_deps(Arc::new(RecordingEventBus::new())));
    // Bare `.git` with no refs/heads → FakeFolderScanner reports has_commits=false.
    let bare = make_git_dir();
    let created = projects
        .create(new_project("Empty", bare.path().to_path_buf()))
        .await
        .unwrap();
    let err = projects
        .set_isolation(created.id(), IsolationMode::Worktrees)
        .await
        .expect_err("no commits");
    assert!(matches!(
        err,
        AppError::Validation(msg) if msg.ends_with("Create first commit")
    ));
}

#[tokio::test]
async fn create_first_commit_rejects_foreign_repo() {
    let projects = ProjectService::new(test_deps(Arc::new(RecordingEventBus::new())));
    let bare = make_git_dir();
    let created = projects
        .create(new_project("HasRepo", bare.path().to_path_buf()))
        .await
        .unwrap();
    assert_eq!(created.repos().len(), 1);
    let err = projects
        .create_first_commit(created.id(), RepoId::from_uuid(Uuid::nil()))
        .await
        .expect_err("foreign");
    assert!(matches!(err, AppError::NotFound { entity: "repo", .. }));
}

#[tokio::test]
async fn create_task_missing_project_is_not_found() {
    let bus = Arc::new(RecordingEventBus::new());
    let deps = test_deps(bus);
    let tasks = TaskService::new(deps);
    let missing = ProjectId::from_uuid(Uuid::from_u128(7));
    let err = tasks
        .create(
            missing,
            TaskTitle::new("Orphan").unwrap(),
            TaskSpec::default(),
            RoleName::new("core").unwrap(),
        )
        .await
        .expect_err("missing project");
    assert!(matches!(
        err,
        AppError::NotFound {
            entity: "project",
            ..
        }
    ));
}
