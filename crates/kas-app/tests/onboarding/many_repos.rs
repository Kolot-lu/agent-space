//! One project folder with five service repos, each with `.env` and `.env.local`, with and
//! without the parent folder being a project repo too.

use super::support::{Fx, empty_findings, env_file, fixture, pending_imports};
use kas_domain::{ChangeAuthor, EnvFileFound, Repo, RepoId, RepoName};
use std::path::{Path, PathBuf};

const SERVICES: [&str; 5] = ["api", "web", "worker", "auth", "billing"];
/// Shared key names on purpose: every service has its own `PORT`, `NODE_ENV` and `DATABASE_URL`.
const DEFAULT_KEYS: [&str; 3] = ["DATABASE_URL", "NODE_ENV", "PORT"];
const LOCAL_KEYS: [&str; 2] = ["DATABASE_URL", "PORT"];

fn service_files(prefix: &str) -> Vec<EnvFileFound> {
    vec![
        env_file(&format!("{prefix}.env"), "default", false, &DEFAULT_KEYS),
        env_file(&format!("{prefix}.env.local"), "local", false, &LOCAL_KEYS),
    ]
}

/// Replaces the project's repos with the five services under `parent` (and `parent` itself
/// first when `parent_is_repo`). Returns `(name, id, root)` in that order.
async fn five_services(
    fx: &Fx,
    parent: &Path,
    parent_is_repo: bool,
) -> Vec<(String, RepoId, PathBuf)> {
    let mut project = fx
        .deps
        .projects
        .get(fx.project)
        .await
        .expect("get")
        .expect("project");
    let mut layout: Vec<(String, PathBuf)> = SERVICES
        .iter()
        .map(|name| ((*name).to_owned(), parent.join(name)))
        .collect();
    if parent_is_repo {
        layout.insert(0, ("platform".to_owned(), parent.to_path_buf()));
    }
    let repos: Vec<Repo> = layout
        .iter()
        .map(|(name, root)| {
            Repo::new(
                RepoId::from_uuid(fx.deps.ids.next_uuid()),
                fx.project,
                RepoName::new(name.clone()).expect("name"),
                root.clone(),
                "main".into(),
                None,
                Vec::new(),
            )
            .expect("repo")
        })
        .collect();
    let rows = repos
        .iter()
        .map(|repo| {
            let name = repo.name().as_str().to_owned();
            (name, repo.id(), repo.path().to_path_buf())
        })
        .collect();
    project.set_repos(repos).expect("repos");
    fx.deps.projects.save(&project).await.expect("save");
    rows
}

/// The detector reports `files` for the repo at `root`.
fn seed(fx: &Fx, root: &Path, files: Vec<EnvFileFound>) {
    let mut found = empty_findings(root);
    found.env_files = files;
    fx.detector.insert(root.to_path_buf(), found);
}

/// Every service repo offers its own two files once; the parent repo (if any) only its own.
async fn assert_each_service_offers_its_files(fx: &Fx, repos: &[(String, RepoId, PathBuf)]) {
    let run = fx
        .service
        .onboard(fx.project, ChangeAuthor::System)
        .await
        .expect("onboard");
    let services = repos.iter().filter(|(name, _, _)| name != "platform");
    let mut expected = Vec::new();
    for (_, id, _) in services {
        expected.push((*id, ".env".to_owned(), "default".to_owned(), 3));
        expected.push((*id, ".env.local".to_owned(), "local".to_owned(), 2));
    }
    if let Some((_, parent, _)) = repos.iter().find(|(name, _, _)| name == "platform") {
        expected.insert(0, (*parent, ".env".to_owned(), "default".to_owned(), 1));
    }
    assert_eq!(pending_imports(fx, run.id).await, expected);
    let (_, note) = fx.notes.recorded().pop().expect("coordinator note");
    for name in SERVICES {
        for file in [".env — 3 keys", ".env.local — 2 keys"] {
            let line = format!("- env file {name}:{file} offered for import");
            assert_eq!(note.matches(&line).count(), 1, "{line} in:\n{note}");
        }
    }
    assert!(note.contains("- keys in several repos"), "{note}");
    assert!(
        note.contains("DATABASE_URL (api, auth, billing, web, worker)"),
        "{note}"
    );
}

#[tokio::test]
async fn five_service_repos_in_a_plain_folder_each_offer_their_own_env_files() {
    let fx = fixture().await;
    let parent = tempfile::tempdir().expect("parent");
    let repos = five_services(&fx, parent.path(), false).await;
    for (_, _, root) in &repos {
        seed(&fx, root, service_files(""));
    }
    assert_each_service_offers_its_files(&fx, &repos).await;
}

#[tokio::test]
async fn parent_repo_does_not_offer_the_service_repos_files_again() {
    let fx = fixture().await;
    let parent = tempfile::tempdir().expect("parent");
    let repos = five_services(&fx, parent.path(), true).await;
    // The parent's own walk also lists every service's files under their folder.
    let mut outer = vec![env_file(".env", "default", false, &["PORT"])];
    for name in SERVICES {
        outer.extend(service_files(&format!("{name}/")));
    }
    seed(&fx, parent.path(), outer);
    for (_, _, root) in repos.iter().skip(1) {
        seed(&fx, root, service_files(""));
    }
    assert_each_service_offers_its_files(&fx, &repos).await;
}
