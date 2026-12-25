//! `send_message` `target`: stored on the message, ids checked against the caller's project.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::common::fixture::fixture;
use super::common::http::call_coord_tool;
use kas_domain::{MessagePage, MessageTarget};

const MISSING: &str = "00000000-0000-0000-0000-000000000099";

fn send_args(worker: &str, target: &str) -> String {
    format!(
        r#"{{"to":"{worker}","kind":"note","subject":"review","body":"please review","target":"{target}"}}"#
    )
}

#[tokio::test]
async fn send_message_stores_a_checked_target() {
    let fx = fixture("kas-mcp-message-target").await;
    let worker = fx.worker_id.to_string();
    call_coord_tool(
        &fx,
        "propose_settings_change",
        r#"{"reason":"index","items":[{"type":"start_indexing"}]}"#,
    )
    .await;
    let sheet = fx
        .app
        .changesets()
        .expect("changesets")
        .list(fx.project_id, false, 5)
        .await
        .expect("list");
    let id = sheet.first().expect("changeset").id();

    let sent = call_coord_tool(
        &fx,
        "send_message",
        &send_args(&worker, &format!("changeset:{id}")),
    )
    .await;
    assert!(sent.contains("sent 1 message"), "{sent}");
    let paged = call_coord_tool(&fx, "send_message", &send_args(&worker, "page:secrets")).await;
    assert!(paged.contains("sent 1 message"), "{paged}");

    let missing = call_coord_tool(
        &fx,
        "send_message",
        &send_args(&worker, &format!("changeset:{MISSING}")),
    )
    .await;
    assert!(missing.contains("not found"), "{missing}");
    let invalid = call_coord_tool(&fx, "send_message", &send_args(&worker, "task:1")).await;
    assert!(!invalid.contains("sent"), "{invalid}");

    let inbox = fx
        .app
        .mailbox()
        .inbox(fx.worker_id, false)
        .await
        .expect("inbox");
    let targets: Vec<_> = inbox.iter().map(kas_domain::Message::target).collect();
    assert_eq!(
        targets,
        vec![
            Some(MessageTarget::Changeset { id }),
            Some(MessageTarget::Page {
                page: MessagePage::Secrets
            }),
        ]
    );
}
