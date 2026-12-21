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

#[tokio::test]
async fn unpack_with_target_proposes_copy_and_refuses_workers() {
    let fx = fixture("kas-mcp-attach-copy").await;
    let packed = store_text(&fx, fx.project_id, "bundle.zip", b"zip-bytes").await;
    let worker = call_worker_tool(
        &fx,
        "unpack_attachment",
        &format!(r#"{{"id":"{}","target":"design"}}"#, packed.id()),
    )
    .await;
    assert!(
        worker.contains("only the coordinator can copy into a repo"),
        "{worker}"
    );

    let safe = call_tool(
        &fx,
        "unpack_attachment",
        &format!(r#"{{"id":"{}","target":"design-copy"}}"#, packed.id()),
    )
    .await;
    assert!(
        safe.contains("unpacked bundle.zip") || safe.contains("already unpacked"),
        "{safe}"
    );
    assert!(safe.contains("proposed copy into"), "{safe}");
    assert!(safe.contains("design-copy"), "{safe}");
    assert!(safe.contains("safe: new folder"), "{safe}");
    assert!(safe.contains("changeset "), "{safe}");

    let repo = project_repo_path(&fx).await;
    std::fs::create_dir_all(repo.join("overwrite-me")).expect("dest");
    let sensitive = call_tool(
        &fx,
        "unpack_attachment",
        &format!(r#"{{"id":"{}","target":"overwrite-me"}}"#, packed.id()),
    )
    .await;
    assert!(
        sensitive.contains("needs approval: overwrites files"),
        "{sensitive}"
    );

    let hidden = call_tool(
        &fx,
        "unpack_attachment",
        &format!(r#"{{"id":"{}","target":".github/hooks"}}"#, packed.id()),
    )
    .await;
    assert!(
        hidden.contains("needs approval: hidden config folder"),
        "{hidden}"
    );

    let bad = call_tool(
        &fx,
        "unpack_attachment",
        &format!(r#"{{"id":"{}","target":".git"}}"#, packed.id()),
    )
    .await;
    assert!(bad.contains("target") || bad.contains(".git"), "{bad}");
}

#[tokio::test]
async fn unpack_with_target_asks_for_repo_when_several_exist() {
    let fx = fixture("kas-mcp-attach-two-repos").await;
    add_second_repo(&fx).await;
    let packed = store_text(&fx, fx.project_id, "bundle.zip", b"zip-bytes").await;
    let text = call_tool(
        &fx,
        "unpack_attachment",
        &format!(r#"{{"id":"{}","target":"design"}}"#, packed.id()),
    )
    .await;
    assert!(text.contains("several repos"), "{text}");
    assert!(text.contains("repo"), "{text}");
}

async fn project_repo_path(fx: &Fixture) -> std::path::PathBuf {
    let project = fx.app.projects().get(fx.project_id).await.expect("project");
    project.repos()[0].path().to_path_buf()
}

async fn add_second_repo(fx: &Fixture) {
    let mut project = fx.app.projects().get(fx.project_id).await.expect("project");
    let extra_root = fx.project_root.join("second-repo");
    std::fs::create_dir_all(&extra_root).expect("dir");
    kas_app::testing::write_bare_git_dir(&extra_root, "main");
    let extra_id = "00000000-0000-0000-0000-000000000042".parse().expect("id");
    let extra_name = kas_domain::RepoName::new("second").expect("name");
    let extra = kas_domain::Repo::new(
        extra_id,
        project.id(),
        extra_name,
        extra_root,
        "main".into(),
        None,
        Vec::new(),
    )
    .expect("repo");
    let mut repos = project.repos().to_vec();
    repos.push(extra);
    project.set_repos(repos).expect("repos");
    fx.app.deps().projects.save(&project).await.expect("save");
}
