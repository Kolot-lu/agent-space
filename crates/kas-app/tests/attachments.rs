//! `AttachmentService`, `send_user_input` and mailbox forwarding on in-memory fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "attachments/copy.rs"]
mod copy;
#[path = "support/same_missing.rs"]
mod same_missing;
#[path = "attachments/scope.rs"]
mod scope;
#[path = "attachments/support.rs"]
mod support;
#[path = "attachments/unpack.rs"]
mod unpack;

use kas_app::{AppError, AttachmentService, MailboxService, MessageDeliverer, ProjectScope};
use kas_domain::{AgentEventKind, AttachmentId, MessageKind, Recipient, Sender};
use std::sync::Arc;
use support::{
    is_validation, mailbox_deps, ready_files, save_idle_worker, spawn_idle, too_large_bytes,
};
use uuid::Uuid;

async fn store_shot(
    service: &AttachmentService,
    project: kas_domain::ProjectId,
) -> kas_domain::Attachment {
    service
        .add_bytes(
            project,
            "shot.png".into(),
            Some("image/png".into()),
            b"png-bytes".to_vec(),
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn add_bytes_ok_empty_and_too_big() {
    let (_hx, _git, project, service) = ready_files().await;
    let stored = store_shot(&service, project.id()).await;
    assert_eq!(stored.name(), "shot.png");
    assert_eq!(stored.mime(), "image/png");
    assert_eq!(stored.size(), 9);
    assert_eq!(
        stored.sha256(),
        "ea80334363eed145dfeee51ebae7dc3f1cd7d0c7879f8bfd2070c061d3c33f56"
    );

    let empty = service
        .add_bytes(project.id(), "empty.txt".into(), None, Vec::new())
        .await
        .unwrap_err();
    assert!(is_validation(&empty));

    let big = service
        .add_bytes(project.id(), "big.bin".into(), None, too_large_bytes())
        .await
        .unwrap_err();
    assert!(matches!(
        big,
        AppError::Validation(ref message)
            if message.contains("File is too large") && message.contains("The limit is 20 MB.")
    ));
}

#[tokio::test]
async fn add_path_ok_missing_directory_and_too_big() {
    let (_hx, _git, project, service) = ready_files().await;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("notes.md");
    std::fs::write(&file, b"# hello").unwrap();
    let stored = service.add_path(project.id(), file).await.unwrap();
    assert_eq!(stored.name(), "notes.md");
    assert_eq!(stored.mime(), "text/markdown");

    let missing = service
        .add_path(project.id(), dir.path().join("nope.txt"))
        .await
        .unwrap_err();
    assert!(matches!(missing, AppError::NotFound { .. }));

    let as_dir = service
        .add_path(project.id(), dir.path().to_path_buf())
        .await
        .unwrap_err();
    assert!(is_validation(&as_dir));

    let big_path = dir.path().join("big.bin");
    std::fs::write(&big_path, too_large_bytes()).unwrap();
    let big = service.add_path(project.id(), big_path).await.unwrap_err();
    assert!(is_validation(&big));
}

#[tokio::test]
async fn image_content_returns_bytes_and_rejects_non_images() {
    let (_hx, _git, project, service) = ready_files().await;
    let image = store_shot(&service, project.id()).await;
    let (loaded, bytes) = service
        .image_content(ProjectScope::Owner, image.id())
        .await
        .unwrap();
    assert_eq!(loaded.id(), image.id());
    assert_eq!(bytes, b"png-bytes");

    let text = service
        .add_bytes(
            project.id(),
            "notes.txt".into(),
            Some("text/plain".into()),
            b"hello".to_vec(),
        )
        .await
        .unwrap();
    let err = service
        .image_content(ProjectScope::Owner, text.id())
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        AppError::Validation(ref message) if message == "Preview is only available for images"
    ));
}

#[tokio::test]
async fn dedupe_returns_the_first_record() {
    let (_hx, _git, project, service) = ready_files().await;
    let first = service
        .add_bytes(project.id(), "one.txt".into(), None, b"same".to_vec())
        .await
        .unwrap();
    let second = service
        .add_bytes(project.id(), "two.txt".into(), None, b"same".to_vec())
        .await
        .unwrap();
    assert_eq!(first.id(), second.id());
    assert_eq!(second.name(), "one.txt");
}

#[tokio::test]
async fn send_user_input_records_ids_and_prompts_with_paths() {
    let (hx, _git, project, files) = ready_files().await;
    let att = files
        .add_bytes(project.id(), "a.txt".into(), None, b"hello".to_vec())
        .await
        .unwrap();
    let (agents, agent) = spawn_idle(&hx, project.id()).await;
    agents
        .send_user_input(
            ProjectScope::Owner,
            agent.id(),
            "see file".into(),
            vec![att.id()],
        )
        .await
        .unwrap();
    let events = hx.deps.event_log.tail(agent.id(), 0, 50).await.unwrap();
    let recorded = events.iter().find_map(|event| match &event.kind {
        AgentEventKind::UserMessage { text, attachments } => {
            Some((text.clone(), attachments.clone()))
        }
        _ => None,
    });
    assert_eq!(recorded, Some(("see file".into(), vec![att.id()])));
    let session = hx.connector.session(agent.id()).unwrap();
    let prompt = session.record().prompt_inputs.last().cloned().unwrap();
    assert_eq!(prompt.text, "see file");
    assert_eq!(prompt.attachments.len(), 1);
    assert_eq!(prompt.attachments[0].id, att.id());
    assert_eq!(prompt.attachments[0].path, files.file_path(&att));
}

#[tokio::test]
async fn send_user_input_missing_or_foreign_is_not_found() {
    let (hx, _git, project, files) = ready_files().await;
    let (agents, agent) = spawn_idle(&hx, project.id()).await;
    let missing = AttachmentId::from_uuid(Uuid::from_u128(99));
    assert_attachment_missing(
        &agents
            .send_user_input(ProjectScope::Owner, agent.id(), "x".into(), vec![missing])
            .await
            .unwrap_err(),
    );

    let other = kas_domain::ProjectId::from_uuid(Uuid::from_u128(7));
    let foreign = files
        .add_bytes(other, "b.txt".into(), None, b"other".to_vec())
        .await
        .unwrap();
    assert_attachment_missing(
        &agents
            .send_user_input(
                ProjectScope::Owner,
                agent.id(),
                "x".into(),
                vec![foreign.id()],
            )
            .await
            .unwrap_err(),
    );
    let events = hx.deps.event_log.tail(agent.id(), 0, 50).await.unwrap();
    assert!(
        events
            .iter()
            .all(|event| !matches!(event.kind, AgentEventKind::UserMessage { .. }))
    );
}

fn assert_attachment_missing(err: &AppError) {
    assert!(matches!(
        err,
        AppError::NotFound {
            entity: "attachment",
            ..
        }
    ));
}

#[tokio::test]
async fn mailbox_forward_stores_ids_and_digest_lists_paths() {
    let (deps, deliverer) = mailbox_deps();
    let project = kas_domain::ProjectId::from_uuid(Uuid::from_u128(900));
    let agent_id = kas_domain::AgentId::from_uuid(deps.ids.next_uuid());
    save_idle_worker(&deps, agent_id, project).await;

    let files = AttachmentService::new(deps.clone());
    let att = files
        .add_bytes(
            project,
            "pic.png".into(),
            Some("image/png".into()),
            b"img".to_vec(),
        )
        .await
        .unwrap();
    let mailbox = MailboxService::new(
        deps.clone(),
        Arc::clone(&deliverer) as Arc<dyn MessageDeliverer>,
    );
    let stored = mailbox
        .send_with_attachments(
            ProjectScope::Owner,
            project,
            Sender::User,
            Recipient::Agent { id: agent_id },
            MessageKind::Note,
            "shot".into(),
            "see this".into(),
            None,
            vec![att.id()],
        )
        .await
        .unwrap();
    assert_eq!(stored[0].attachments(), &[att.id()]);
    let recorded = deliverer.recorded();
    assert_eq!(recorded.len(), 1);
    let path = files.file_path(&att);
    assert!(
        recorded[0]
            .1
            .contains("Attached files (open them with your file tools):")
    );
    assert!(recorded[0].1.contains(&path.display().to_string()));
    assert!(recorded[0].1.contains("pic.png"));
}
