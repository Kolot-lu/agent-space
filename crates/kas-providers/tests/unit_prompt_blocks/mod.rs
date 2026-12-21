#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::*;
use kas_domain::{AttachmentId, AttachmentKind};
use uuid::Uuid;

fn caps(image: bool, embedded_context: bool) -> PromptCapabilities {
    PromptCapabilities::new()
        .image(image)
        .embedded_context(embedded_context)
}

async fn plain_blocks(
    text: &str,
    attachments: &[PromptAttachment],
    caps: &PromptCapabilities,
) -> Vec<ContentBlock> {
    prompt_blocks(text, attachments, caps, None).await
}

fn attachment(
    dir: &Path,
    name: &str,
    mime: &str,
    kind: AttachmentKind,
    size: u64,
    bytes: Option<&[u8]>,
) -> PromptAttachment {
    let path = dir.join(name);
    if let Some(bytes) = bytes {
        std::fs::write(&path, bytes).expect("write attachment");
    }
    PromptAttachment {
        id: AttachmentId::from_uuid(Uuid::nil()),
        name: name.to_owned(),
        mime: mime.to_owned(),
        kind,
        size,
        path,
    }
}

fn text_of(blocks: &[ContentBlock]) -> &str {
    match blocks.first() {
        Some(ContentBlock::Text(text)) => text.text.as_str(),
        _ => "",
    }
}

fn kinds(blocks: &[ContentBlock]) -> Vec<&'static str> {
    blocks
        .iter()
        .map(|block| match block {
            ContentBlock::Image(_) => "image",
            ContentBlock::Resource(_) => "resource",
            ContentBlock::Text(_) => "text",
            _ => "other",
        })
        .collect()
}

#[tokio::test]
async fn prompt_blocks_table() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    let image = attachment(
        root,
        "shot.png",
        "image/png",
        AttachmentKind::Image,
        4,
        Some(b"png!"),
    );
    let big = attachment(
        root,
        "big.png",
        "image/png",
        AttachmentKind::Image,
        IMAGE_MAX_BYTES + 1,
        Some(b"png"),
    );
    let notes = attachment(
        root,
        "notes.txt",
        "text/plain",
        AttachmentKind::Text,
        5,
        Some(b"hello"),
    );
    let long = attachment(
        root,
        "long.txt",
        "text/plain",
        AttachmentKind::Text,
        TEXT_MAX_BYTES + 1,
        Some(b"hello"),
    );
    let raw = attachment(
        root,
        "raw.txt",
        "text/plain",
        AttachmentKind::Text,
        2,
        Some(&[0xff, 0xfe]),
    );
    let pdf = attachment(
        root,
        "doc.pdf",
        "application/pdf",
        AttachmentKind::Other,
        4,
        Some(b"%PDF"),
    );

    let image_ok = plain_blocks("look", std::slice::from_ref(&image), &caps(true, false)).await;
    assert_eq!(kinds(&image_ok), ["text", "image"]);
    assert_eq!(text_of(&image_ok), "look");
    assert!(
        matches!(&image_ok[1], ContentBlock::Image(block) if block.mime_type == "image/png"),
        "expected image/png block"
    );

    let image_big = plain_blocks("look", std::slice::from_ref(&big), &caps(true, false)).await;
    assert_eq!(kinds(&image_big), ["text"]);
    assert!(text_of(&image_big).contains("big.png"));

    let image_nocap = plain_blocks("look", std::slice::from_ref(&image), &caps(false, true)).await;
    assert_eq!(kinds(&image_nocap), ["text"]);
    assert!(text_of(&image_nocap).contains(&image.path.display().to_string()));

    let text_ok = plain_blocks("read", std::slice::from_ref(&notes), &caps(false, true)).await;
    assert_eq!(kinds(&text_ok), ["text", "resource"]);
    assert_eq!(text_of(&text_ok), "read");
    assert!(
        matches!(
            &text_ok[1],
            ContentBlock::Resource(resource)
                if matches!(
                    &resource.resource,
                    EmbeddedResourceResource::TextResourceContents(text)
                        if text.mime_type.as_deref() == Some("text/plain") && text.text == "hello"
                )
        ),
        "expected embedded text/plain resource"
    );

    let text_big = plain_blocks("read", std::slice::from_ref(&long), &caps(false, true)).await;
    assert_eq!(kinds(&text_big), ["text"]);
    assert!(text_of(&text_big).contains("long.txt"));

    let text_raw = plain_blocks("read", std::slice::from_ref(&raw), &caps(false, true)).await;
    assert_eq!(kinds(&text_raw), ["text"]);
    assert!(text_of(&text_raw).contains("raw.txt"));

    let other = plain_blocks("read", std::slice::from_ref(&pdf), &caps(true, true)).await;
    assert_eq!(kinds(&other), ["text"]);
    assert!(text_of(&other).contains("doc.pdf"));

    let mixed = plain_blocks(
        "see",
        &[image.clone(), pdf.clone(), notes.clone()],
        &caps(true, true),
    )
    .await;
    assert_eq!(kinds(&mixed), ["text", "image", "resource"]);
    assert!(text_of(&mixed).contains("doc.pdf"));
    assert!(!text_of(&mixed).contains("shot.png"));

    let none = plain_blocks("hello", &[], &caps(true, true)).await;
    assert_eq!(none.len(), 1);
    assert_eq!(text_of(&none), "hello");
}

#[tokio::test]
async fn missing_image_falls_back_with_mark() {
    let dir = tempfile::tempdir().expect("tempdir");
    let gone = attachment(
        dir.path(),
        "gone.png",
        "image/png",
        AttachmentKind::Image,
        3,
        None,
    );
    let blocks = plain_blocks("look", std::slice::from_ref(&gone), &caps(true, false)).await;
    assert_eq!(kinds(&blocks), ["text"]);
    assert!(text_of(&blocks).contains("(file missing)"));
}

#[tokio::test]
async fn headless_prompt_lists_every_attachment() {
    let dir = tempfile::tempdir().expect("tempdir");
    let file = attachment(
        dir.path(),
        "shot.png",
        "image/png",
        AttachmentKind::Image,
        512,
        Some(b"png"),
    );
    let text = headless_prompt_text("see", std::slice::from_ref(&file)).await;
    assert!(text.starts_with("see\n\nAttached files (open them with your file tools):"));
    assert!(text.contains(&file.path.display().to_string()));
    assert!(text.contains("512 B"));
}

#[tokio::test]
async fn text_attachment_is_masked_before_embed() {
    let dir = tempfile::tempdir().expect("tempdir");
    let notes = attachment(
        dir.path(),
        "notes.txt",
        "text/plain",
        AttachmentKind::Text,
        24,
        Some(b"token fake-attach-secret"),
    );
    let name = kas_domain::SecretName::new("TOKEN").expect("name");
    let value = kas_domain::SecretValue::new("fake-attach-secret").expect("value");
    let redactor = kas_domain::Redactor::new([(&name, &value)]);
    let blocks = prompt_blocks(
        "read",
        std::slice::from_ref(&notes),
        &caps(false, true),
        Some(&redactor),
    )
    .await;
    assert!(
        matches!(
            &blocks[1],
            ContentBlock::Resource(resource)
                if matches!(
                    &resource.resource,
                    EmbeddedResourceResource::TextResourceContents(text)
                        if text.text == "token ‹secret:TOKEN›"
                )
        ),
        "embedded text should be masked"
    );
}
