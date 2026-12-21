use super::*;
use kas_app::PromptAttachment;
use kas_domain::{AttachmentId, AttachmentKind};

fn png_attachment(path: PathBuf) -> PromptAttachment {
    PromptAttachment {
        id: AttachmentId::from_uuid(Uuid::nil()),
        name: "shot.png".into(),
        mime: "image/png".into(),
        kind: AttachmentKind::Image,
        size: 4,
        path,
    }
}

async fn prompt_png(
    script: &str,
) -> (Arc<dyn AgentSession>, Arc<RecordingSink>, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("shot.png");
    std::fs::write(&path, b"png!").expect("write png");
    let (session, sink, _connector) = start_session(script).await;
    session
        .prompt(PromptInput {
            text: "look at shot".into(),
            attachments: vec![png_attachment(path)],
            redactor: None,
        })
        .await
        .expect("prompt");
    (session, sink, dir)
}

async fn assert_echo(sink: &RecordingSink, expected: &str) {
    let events = wait_for_text_and_end_turn(sink, expected).await;
    assert!(has_assistant_text(&events, expected), "events: {events:?}");
}

#[tokio::test]
async fn image_capability_sends_image_block() {
    let (session, sink, _dir) = prompt_png("attach-caps.json").await;
    assert_echo(&sink, "blocks: text,image(image/png)").await;
    session.close().await.expect("close");
}

#[tokio::test]
async fn no_capability_falls_back_to_path_text() {
    let (session, sink, _dir) = prompt_png("attach-nocaps.json").await;
    assert_echo(&sink, "blocks: text").await;
    session.close().await.expect("close");
}
