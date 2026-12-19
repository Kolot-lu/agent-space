use super::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[tokio::test]
async fn create_plain_folder_inplace_no_repos_in_place() {
    let (bus, projects) = project_service();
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
    let (_root, root_path, scanner, projects) = project_service_with_root();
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
    let (_bus, projects) = project_service();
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
    let (_root, root_path, scanner, projects) = project_service_with_root();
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
    let (_bus, projects) = project_service();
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
    let (_bus, projects) = project_service();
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
async fn create_treats_verbatim_and_plain_roots_as_one_folder() {
    let (scanner, repo, projects) = project_service_with_scanner();
    let stored_root = PathBuf::from(r"\\?\C:\x\proj");
    let scan_root = PathBuf::from(r"C:\x\proj");
    let stored = seeded_project("Alpha", &stored_root, None);
    repo.save(&stored).await.expect("seed stored project");

    scanner.script(
        scan_root.clone(),
        Ok(FolderScan {
            root: scan_root.clone(),
            root_is_repo: false,
            repos: Vec::new(),
            has_other_files: false,
        }),
    );
    let err = projects
        .create(new_project("Beta", scan_root))
        .await
        .expect_err("duplicate folder");
    assert!(
        matches!(
            err,
            AppError::AlreadyExists { entity: "project", ref id }
                if id.contains("Alpha")
        ),
        "unexpected error: {err:?}"
    );
}

#[tokio::test]
async fn rescan_keeps_repo_id_when_stored_path_is_verbatim() {
    let (scanner, repo, projects) = project_service_with_scanner();
    let stored_root = PathBuf::from(r"\\?\C:\x\proj");
    let stored_repo = stored_root.clone();
    let scan_repo = PathBuf::from(r"C:\x\proj");
    let scan_root = if scan_repo.is_absolute() {
        scan_repo.clone()
    } else {
        // `C:\…` is not absolute on Unix; rescan still writes scan.root through set_root.
        kas_domain::test_support::abs_path("plain-proj")
    };
    let stored = seeded_project("Alpha", &stored_root, Some(stored_repo));
    let repo_id = stored.repos()[0].id();
    repo.save(&stored).await.expect("seed stored project");

    scanner.script(
        stored_root,
        Ok(FolderScan {
            root: scan_root,
            root_is_repo: true,
            repos: vec![detected_repo(scan_repo.clone(), true)],
            has_other_files: false,
        }),
    );
    let rescanned = projects.rescan(stored.id()).await.expect("rescan");
    assert_eq!(rescanned.repos().len(), 1);
    assert_eq!(rescanned.repos()[0].id(), repo_id);
    assert_eq!(rescanned.repos()[0].path(), scan_repo.as_path());
}

fn project_service_with_scanner() -> (
    Arc<FakeFolderScanner>,
    Arc<dyn kas_app::ProjectRepo>,
    ProjectService,
) {
    let bus = Arc::new(RecordingEventBus::new());
    let mut deps = test_deps(Arc::clone(&bus));
    let scanner = Arc::new(FakeFolderScanner::new());
    deps.folder_scanner = Arc::clone(&scanner) as Arc<dyn kas_app::FolderScanner>;
    let repo = Arc::clone(&deps.projects);
    (scanner, repo, ProjectService::new(deps))
}

fn seeded_project(name: &str, root: &Path, repo_path: Option<PathBuf>) -> Project {
    let mut project = Project::new(
        ProjectId::from_uuid(Uuid::now_v7()),
        ProjectName::new(name).expect("name"),
        time::OffsetDateTime::UNIX_EPOCH,
    );
    project
        .set_root(kas_domain::test_support::abs_path("seed-root"))
        .expect("absolute seed root");
    if let Some(path) = repo_path.as_ref() {
        let repo = Repo::new(
            RepoId::from_uuid(Uuid::now_v7()),
            project.id(),
            RepoName::new("main").expect("repo name"),
            path.clone(),
            "main".into(),
            None,
            Vec::new(),
        )
        .expect("repo");
        project.set_repos(vec![repo]).expect("repos");
    }
    let mut value = serde_json::to_value(&project).expect("serialize project");
    value["root"] = serde_json::json!(root.to_string_lossy());
    if let Some(path) = repo_path {
        value["repos"][0]["path"] = serde_json::json!(path.to_string_lossy());
    }
    serde_json::from_value(value).expect("project with stored path")
}
