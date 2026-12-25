//! `.env` files in a backend subfolder: as a folder of the main repo and as its own nested repo.

use super::support::{Fx, empty_findings, env_file, fixture, pending_imports};
use kas_app::Onboarding;
use kas_domain::{ChangeAuthor, Repo, RepoFindings, RepoId};
use std::path::{Path, PathBuf};

const DEFAULT_KEYS: [&str; 6] = [
    "DB_PASSWORD",
    "MAX_HEAP",
    "NODE_ENV",
    "PORT",
    "REQUEST_TIMEOUT",
    "SAMPLE_RATE",
];
const LOCAL_KEYS: [&str; 3] = ["CACHE_TTL", "DB_PASSWORD", "PORT"];

/// What the detector reports for the backend files under `prefix` (`env.test` is not an env file).
fn backend_findings(root: &Path, prefix: &str) -> RepoFindings {
    let mut found = empty_findings(root);
    found.env_files = vec![
        env_file(&format!("{prefix}.env"), "default", false, &DEFAULT_KEYS),
        env_file(
            &format!("{prefix}.env.example"),
            "default",
            true,
            &["NODE_ENV", "PORT"],
        ),
        env_file(&format!("{prefix}.env.local"), "local", false, &LOCAL_KEYS),
    ];
    found
}

async fn repo_ids(fx: &Fx) -> (RepoId, RepoId) {
    let project = fx.deps.projects.get(fx.project).await.expect("get");
    let repos = project.expect("project").repos().to_vec();
    let id = |path: &Path| {
        repos
            .iter()
            .find(|repo| repo.path() == path)
            .expect("repo")
            .id()
    };
    (id(&fx.path_a), id(&fx.path_b))
}

/// Seeds both repos (the second one at `backend_root`), runs onboarding and returns the run.
async fn run(
    fx: &Fx,
    main: RepoFindings,
    backend_root: &Path,
    backend: RepoFindings,
) -> Onboarding {
    fx.detector.insert(fx.path_a.clone(), main);
    fx.detector.insert(backend_root.to_path_buf(), backend);
    fx.service
        .onboard(fx.project, ChangeAuthor::System)
        .await
        .expect("onboard")
}

/// Moves the project's second repo into the `api-backend` folder of the first one.
async fn nest_second_repo(fx: &Fx) -> PathBuf {
    let mut project = fx
        .deps
        .projects
        .get(fx.project)
        .await
        .expect("get")
        .expect("project");
    let root = fx.path_a.join("api-backend");
    let repos = project
        .repos()
        .iter()
        .map(|repo| {
            if repo.path() != fx.path_b {
                return repo.clone();
            }
            Repo::new(
                repo.id(),
                fx.project,
                repo.name().clone(),
                root.clone(),
                repo.default_branch().to_owned(),
                None,
                Vec::new(),
            )
            .expect("nested repo")
        })
        .collect();
    project.set_repos(repos).expect("repos");
    fx.deps.projects.save(&project).await.expect("save");
    root
}

fn rows(repo: RepoId, prefix: &str) -> [(RepoId, String, String, usize); 2] {
    [
        (repo, format!("{prefix}.env"), "default".into(), 6),
        (repo, format!("{prefix}.env.local"), "local".into(), 3),
    ]
}

#[tokio::test]
async fn backend_subfolder_env_files_get_one_pending_import_each() {
    let fx = fixture().await;
    let (main, _) = repo_ids(&fx).await;
    let found = backend_findings(&fx.path_a, "api-backend/");
    let done = run(&fx, found, &fx.path_b, empty_findings(&fx.path_b)).await;
    assert_eq!(
        pending_imports(&fx, done.id).await,
        rows(main, "api-backend/")
    );
    let (_, note) = fx.notes.recorded().pop().expect("coordinator note");
    assert!(
        !note.contains("keys in several repos"),
        "one repo only: {note}"
    );
}

#[tokio::test]
async fn backend_that_is_its_own_repo_offers_each_file_once_from_that_repo() {
    let fx = fixture().await;
    let (main, backend) = repo_ids(&fx).await;
    let backend_root = nest_second_repo(&fx).await;
    // The main repo's walk also sees the nested repo's files under their subfolder path, plus a
    // sibling folder with a similar name and a nested git folder that is not a project repo.
    let mut outer = backend_findings(&fx.path_a, "api-backend/");
    outer.env_files.extend([
        env_file("api-backend-old/.env", "default", false, &["PORT"]),
        env_file("tools/vendored/.env", "default", false, &["PORT"]),
    ]);
    let inner = backend_findings(&backend_root, "");
    let done = run(&fx, outer, &backend_root, inner).await;
    let mut expected = vec![
        (
            main,
            "api-backend-old/.env".to_owned(),
            "default".to_owned(),
            1,
        ),
        (
            main,
            "tools/vendored/.env".to_owned(),
            "default".to_owned(),
            1,
        ),
    ];
    expected.extend(rows(backend, ""));
    assert_eq!(pending_imports(&fx, done.id).await, expected);
    let (_, main_found) = done
        .findings
        .iter()
        .find(|(repo, _)| *repo == main)
        .expect("main findings");
    assert_eq!(main_found.env_files.len(), 2, "{:?}", main_found.env_files);
}
