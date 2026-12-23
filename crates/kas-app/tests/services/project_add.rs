//! Adding, removing and restatusing repositories.

use super::*;
use kas_domain::{AgentWorkspace, RepoId};
use std::path::Path;
use std::sync::Arc;

fn git_dir_named(parent: &Path, name: &str) -> PathBuf {
    let path = parent.join(name);
    std::fs::create_dir_all(&path).unwrap();
    write_bare_git_dir(&path, "main");
    path
}

async fn created_project() -> (tempfile::TempDir, kas_app::Deps, ProjectService, Project) {
    let bus = Arc::new(RecordingEventBus::new());
    let deps = test_deps(Arc::clone(&bus));
    let projects = ProjectService::new(deps.clone());
    let root = make_git_dir();
    let created = projects
        .create(new_project("Shop", root.path().to_path_buf()))
        .await
        .expect("create");
    (root, deps, projects, created)
}

#[tokio::test]
async fn add_repo_accepts_a_git_folder_and_rejects_plain_and_duplicates() {
    let (_root, _deps, projects, created) = created_project().await;
    let extra_parent = tempfile::tempdir().unwrap();
    let extra = git_dir_named(extra_parent.path(), "libs");
    let added = projects.add_repo(created.id(), &extra).await.expect("add");
    assert_eq!(added.repos().len(), 2);
    assert!(
        added
            .repos()
            .iter()
            .any(|repo| repo.name().as_str() == "libs")
    );

    let again = projects
        .add_repo(created.id(), &extra)
        .await
        .expect_err("dup path");
    assert!(matches!(
        again,
        AppError::AlreadyExists { entity: "repo", .. }
    ));

    let other_parent = tempfile::tempdir().unwrap();
    let twin = git_dir_named(other_parent.path(), "libs");
    let dup_name = projects
        .add_repo(created.id(), &twin)
        .await
        .expect_err("dup name");
    assert!(matches!(
        dup_name,
        AppError::AlreadyExists { entity: "repo", .. }
    ));

    let plain = tempfile::tempdir().unwrap();
    let not_repo = projects
        .add_repo(created.id(), plain.path())
        .await
        .expect_err("plain");
    assert!(matches!(not_repo, AppError::Validation(_)), "{not_repo}");
}

#[tokio::test]
async fn remove_repo_refuses_the_last_and_promotes_primary() {
    let (_root, _deps, projects, created) = created_project().await;
    let last = created.repos()[0].id();
    let err = projects
        .remove_repo(created.id(), last)
        .await
        .expect_err("last");
    assert!(
        matches!(err, AppError::Validation(ref msg) if msg.contains("last repository")),
        "{err}"
    );

    let extra_parent = tempfile::tempdir().unwrap();
    let extra = git_dir_named(extra_parent.path(), "web");
    let with_extra = projects.add_repo(created.id(), &extra).await.expect("add");
    let primary = with_extra.primary_repo().expect("primary").id();
    let extra_id = with_extra
        .repos()
        .iter()
        .find(|repo| repo.id() != primary)
        .expect("extra")
        .id();
    let after = projects
        .remove_repo(created.id(), primary)
        .await
        .expect("remove primary");
    assert_eq!(after.repos().len(), 1);
    assert_eq!(after.repos()[0].id(), extra_id);
    assert!(after.repos()[0].is_primary());
}

#[tokio::test]
async fn remove_repo_refuses_while_an_agent_holds_a_checkout() {
    let (_root, deps, projects, created) = created_project().await;
    let extra_parent = tempfile::tempdir().unwrap();
    let extra = git_dir_named(extra_parent.path(), "web");
    let with_extra = projects.add_repo(created.id(), &extra).await.expect("add");
    let extra_id = with_extra
        .repos()
        .iter()
        .find(|repo| repo.name().as_str() == "web")
        .expect("web")
        .id();
    let agent_id = kas_app::testing::save_named_agent(
        &deps,
        created.id(),
        "holder",
        kas_domain::AgentKind::Worker,
    )
    .await;
    let mut agent = deps.agents.get(agent_id).await.unwrap().unwrap();
    agent.set_workspace(AgentWorkspace::Worktree {
        cwd: extra.clone(),
        repo: extra_id,
        others: Vec::new(),
        read_only: Vec::new(),
    });
    deps.agents.save(&agent).await.unwrap();
    let err = projects
        .remove_repo(created.id(), extra_id)
        .await
        .expect_err("checkout");
    let text = err.to_string();
    assert!(text.contains("holder"), "{text}");
}

#[tokio::test]
async fn rescan_keeps_a_manually_added_repo_outside_the_root() {
    let (_root, _deps, projects, created) = created_project().await;
    let extra_parent = tempfile::tempdir().unwrap();
    let extra = git_dir_named(extra_parent.path(), "sdk");
    let added = projects.add_repo(created.id(), &extra).await.expect("add");
    let extra_id = added
        .repos()
        .iter()
        .find(|repo| repo.name().as_str() == "sdk")
        .expect("sdk")
        .id();
    let rescanned = projects.rescan(created.id()).await.expect("rescan");
    assert!(
        rescanned.repos().iter().any(|repo| repo.id() == extra_id),
        "{:?}",
        rescanned.repos()
    );
}

#[tokio::test]
async fn repo_statuses_cover_every_repo() {
    let (_root, _deps, projects, created) = created_project().await;
    let rows = projects.repo_statuses(created.id()).await.expect("status");
    assert_eq!(rows.len(), created.repos().len());
    let ids: Vec<RepoId> = rows.iter().map(|(id, _)| *id).collect();
    assert_eq!(
        ids,
        created
            .repos()
            .iter()
            .map(kas_domain::Repo::id)
            .collect::<Vec<_>>()
    );
}
