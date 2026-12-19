//! MCP HTTP tests: mailbox attachments and attachment lookup.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::support::call_tool;
use crate::common::fixture::{Fixture, fixture};
use kas_app::testing::{monogram_new_project, write_bare_git_dir};
use kas_domain::Attachment;

async fn store_text(
    fx: &Fixture,
    project: kas_domain::ProjectId,
    name: &str,
    body: &[u8],
) -> Attachment {
    fx.app
        .attachments()
        .add_bytes(
            project,
            name.into(),
            Some("text/plain".into()),
            body.to_vec(),
        )
        .await
        .expect("store")
}

async fn send_note_with(fx: &Fixture, attachment_id: &str) -> String {
    call_tool(
        fx,
        "send_message",
        &format!(
            r#"{{"to":"{}","kind":"note","subject":"s","body":"b","attachments":["{attachment_id}"]}}"#,
            fx.worker_id
        ),
    )
    .await
}

#[tokio::test]
async fn send_message_stores_attachment_ids_and_hides_foreign_ids() {
    let fx = fixture("kas-mcp-attach-wt").await;
    let stored = store_text(&fx, fx.project_id, "notes.txt", b"hello").await;
    let sent = send_note_with(&fx, &stored.id().to_string()).await;
    assert!(sent.contains("sent 1"), "{sent}");
    let messages = fx
        .app
        .mailbox()
        .list_by_project(fx.project_id, 10)
        .await
        .expect("messages");
    assert_eq!(messages[0].attachments(), &[stored.id()]);

    let other_git = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(other_git.path(), "main");
    let other = fx
        .app
        .projects()
        .create(monogram_new_project(
            "Other",
            other_git.path().to_path_buf(),
        ))
        .await
        .expect("other project");
    let foreign = store_text(&fx, other.id(), "foreign.txt", b"nope").await;
    let _keep = other_git;
    let text = send_note_with(&fx, &foreign.id().to_string()).await;
    assert!(text.contains("not found"), "{text}");
}

#[tokio::test]
async fn list_and_get_attachment_text() {
    let fx = fixture("kas-mcp-attach-list").await;
    let stored = store_text(&fx, fx.project_id, "notes.txt", b"hello").await;
    let path = fx
        .app
        .attachments()
        .file_path(&stored)
        .display()
        .to_string();
    let listed = call_tool(&fx, "list_attachments", "{}").await;
    assert!(listed.contains("notes.txt"), "{listed}");
    assert!(listed.contains(&path), "{listed}");
    let got = call_tool(
        &fx,
        "get_attachment",
        &format!(r#"{{"id":"{}"}}"#, stored.id()),
    )
    .await;
    assert!(got.contains(&stored.id().to_string()), "{got}");
    assert!(got.contains(&path), "{got}");
    let missing = call_tool(
        &fx,
        "get_attachment",
        r#"{"id":"00000000-0000-7000-8000-000000000099"}"#,
    )
    .await;
    assert!(missing.contains("not found"), "{missing}");
}
