//! MCP HTTP tests: mailbox attachments and attachment lookup.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::support::call_tool;
use crate::common::LIST_BODY;
use crate::common::fixture::{Fixture, fixture};
use crate::common::http::{call_worker_tool, post_ok, router_for, tool_names};
use kas_domain::Attachment;
use kas_mcp::ToolsetKind;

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

    let (other_git, other) = crate::common::fixture::create_other_project(&fx).await;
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

#[tokio::test]
async fn unpack_attachment_is_listed_and_reports_text() {
    let fx = fixture("kas-mcp-attach-unpack").await;
    for (kind, token) in [
        (ToolsetKind::Coordinator, "tok-coord"),
        (ToolsetKind::Worker, "tok-worker"),
    ] {
        let listed = post_ok(router_for(&fx, kind), token, LIST_BODY).await;
        let names = tool_names(&listed);
        assert!(
            names.iter().any(|name| name == "unpack_attachment"),
            "{names:?}"
        );
    }

    let packed = store_text(&fx, fx.project_id, "bundle.zip", b"zip-bytes").await;
    let first = call_tool(
        &fx,
        "unpack_attachment",
        &format!(r#"{{"id":"{}"}}"#, packed.id()),
    )
    .await;
    assert!(first.contains("unpacked bundle.zip"), "{first}");
    assert!(first.contains("files="), "{first}");
    let again = call_worker_tool(
        &fx,
        "unpack_attachment",
        &format!(r#"{{"id":"{}"}}"#, packed.id()),
    )
    .await;
    assert!(again.contains("already unpacked bundle.zip"), "{again}");

    let text = store_text(&fx, fx.project_id, "notes.txt", b"hello").await;
    let refused = call_tool(
        &fx,
        "unpack_attachment",
        &format!(r#"{{"id":"{}"}}"#, text.id()),
    )
    .await;
    assert!(
        refused.contains("Not an archive (zip, tar or tar.gz)"),
        "{refused}"
    );
}
