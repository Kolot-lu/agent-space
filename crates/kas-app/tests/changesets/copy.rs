//! Applying `CopyAttachment` and failing a stale safe target.

use super::support::{agent_author, fixture, propose};
use kas_app::{AttachmentService, ProjectScope};
use kas_domain::{AttachmentId, ChangeKind, ItemStatus};
use std::path::PathBuf;

#[tokio::test]
async fn apply_copies_and_race_fails_when_target_appears() {
    let fx = fixture().await;
    let stored = store_and_unpack(&fx).await;
    let dest = fx.repo_path.join("copied-in");
    let sheet = propose(
        &fx,
        agent_author(&fx),
        "copy pack",
        vec![copy_kind(&fx, stored, "copied-in", false)],
    )
    .await;
    assert!(matches!(sheet.items()[0].status(), ItemStatus::Applied));
    assert!(dest.join("copied.txt").is_file());

    std::fs::create_dir_all(fx.repo_path.join("raced")).expect("race dir");
    let raced = propose(
        &fx,
        agent_author(&fx),
        "copy race",
        vec![copy_kind(&fx, stored, "raced", false)],
    )
    .await;
    match raced.items()[0].status() {
        ItemStatus::Failed { error } => {
            assert!(error.contains("Target folder already exists"), "{error}");
        }
        other => panic!("expected failed, got {other:?}"),
    }
}

#[tokio::test]
async fn other_project_repo_is_not_found_on_copy() {
    let fx = fixture().await;
    let stored = store_and_unpack(&fx).await;
    let other = fx
        .deps
        .projects
        .get(fx.other)
        .await
        .expect("other")
        .expect("project");
    let foreign = other.repos().first().expect("repo").id();
    let sheet = propose(
        &fx,
        agent_author(&fx),
        "foreign repo",
        vec![ChangeKind::CopyAttachment {
            attachment: stored,
            name: "pack.zip".into(),
            repo: foreign,
            target: PathBuf::from("design"),
            overwrite: false,
        }],
    )
    .await;
    match sheet.items()[0].status() {
        ItemStatus::Failed { error } => {
            assert!(error.contains("not found"), "{error}");
        }
        other => panic!("expected failed, got {other:?}"),
    }
}

async fn store_and_unpack(fx: &super::support::Fx) -> AttachmentId {
    let service = AttachmentService::new(fx.deps.clone());
    let stored = service
        .add_bytes(
            fx.project,
            "pack.zip".into(),
            Some("application/zip".into()),
            b"PK".to_vec(),
        )
        .await
        .expect("store");
    service
        .unpack(ProjectScope::Project(fx.project), stored.id())
        .await
        .expect("unpack");
    stored.id()
}

fn copy_kind(
    fx: &super::support::Fx,
    attachment: AttachmentId,
    target: &str,
    overwrite: bool,
) -> ChangeKind {
    ChangeKind::CopyAttachment {
        attachment,
        name: "pack.zip".into(),
        repo: fx.repo,
        target: PathBuf::from(target),
        overwrite,
    }
}
