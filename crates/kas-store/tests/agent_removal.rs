//! A removed agent on a real database: its name is free, its rows stay and it stays removed.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use kas_app::{
    AgentRepo, AttachmentRepo, PreviewRepo, ProjectRepo, PromptQueueRepo, ScreenshotLink,
};
use kas_domain::{AgentId, Attachment, AttachmentId, ProjectId, QueuedPrompt, QueuedPromptId};
use time::OffsetDateTime;
use uuid::Uuid;

#[tokio::test]
async fn removal_frees_the_name_and_keeps_every_row() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("removal.db");
    let at = OffsetDateTime::UNIX_EPOCH;
    let project = ProjectId::from_uuid(Uuid::from_u128(1));
    let old_id = AgentId::from_uuid(Uuid::from_u128(2));
    let new_id = AgentId::from_uuid(Uuid::from_u128(3));
    {
        let store = kas_store::open(&path).expect("open");
        let row = common::sample_project(project, "removal");
        store.projects().save(&row).await.expect("project");
        let mut old = common::sample_worker(old_id, project, "ann");
        store.agents().save(&old).await.expect("agent");

        let queued = QueuedPrompt::new(
            QueuedPromptId::from_uuid(Uuid::from_u128(4)),
            old_id,
            "after this turn".into(),
            Vec::new(),
            at,
        )
        .expect("queued");
        store.prompt_queue().save(&queued).await.expect("queue");
        let shot = Attachment::new(
            AttachmentId::from_uuid(Uuid::from_u128(5)),
            project,
            "shot.png".into(),
            "image/png".into(),
            1,
            "a".repeat(64),
            at,
        )
        .expect("attachment");
        store.attachments().save(&shot).await.expect("attachment");
        let link = ScreenshotLink {
            attachment: shot.id(),
            agent: old_id,
            port: 3000,
            path: "/".into(),
            created_at: at,
        };
        store.preview().save_screenshot(&link).await.expect("link");

        old.remove(at).expect("remove");
        store.agents().save(&old).await.expect("save removed");
        let new = common::sample_worker(new_id, project, "ann");
        store.agents().save(&new).await.expect("same name");
    }

    let store = kas_store::open(&path).expect("reopen");
    let old = store.agents().get(old_id).await.unwrap().expect("kept");
    assert!(old.is_removed());
    assert_eq!(old.name().as_str(), "ann");
    let present = store.agents().list_by_project(project).await.unwrap();
    assert_eq!(
        present
            .iter()
            .map(kas_domain::Agent::id)
            .collect::<Vec<_>>(),
        [new_id]
    );
    let all = store.agents().list_all_by_project(project).await.unwrap();
    assert_eq!(all.len(), 2);
    assert!(all.iter().all(|a| a.name().as_str() == "ann"));
    assert_eq!(store.prompt_queue().list(old_id).await.unwrap().len(), 1);
    let shots = store.preview().list_screenshots(old_id, 10).await.unwrap();
    assert_eq!(shots.len(), 1);
}
