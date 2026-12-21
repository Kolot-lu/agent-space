//! Maps prompt attachments to ACP content blocks or path-fallback text.

use agent_client_protocol::v1::schema::{
    ContentBlock, EmbeddedResource, EmbeddedResourceResource, ImageContent, PromptCapabilities,
    TextContent, TextResourceContents,
};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use kas_app::{PromptAttachment, append_prompt_fallback};
use kas_domain::AttachmentKind;
use std::path::Path;

const IMAGE_MAX_BYTES: u64 = 5 * 1024 * 1024;
const TEXT_MAX_BYTES: u64 = 256 * 1024;

enum MappedAttachment {
    Block(Box<ContentBlock>),
    Fallback { missing: bool },
}

/// Builds the ACP prompt: a text block first, then one block per attachment that can be inlined.
///
/// Attachments that cannot be inlined are listed on the text block as path-fallback lines.
/// A missing file never fails the prompt: it is listed with `(file missing)`.
pub(crate) async fn prompt_blocks(
    text: &str,
    attachments: &[PromptAttachment],
    caps: &PromptCapabilities,
    redactor: Option<&kas_domain::Redactor>,
) -> Vec<ContentBlock> {
    let mut extra = Vec::new();
    let mut fallback_flags = Vec::new();
    for attachment in attachments {
        match map_attachment(attachment, caps, redactor).await {
            MappedAttachment::Block(block) => extra.push(*block),
            MappedAttachment::Fallback { missing } => fallback_flags.push((attachment, missing)),
        }
    }
    let prompt_text = append_prompt_fallback(text, &fallback_flags);
    let mut blocks = Vec::with_capacity(extra.len().saturating_add(1));
    blocks.push(ContentBlock::Text(TextContent::new(prompt_text)));
    blocks.extend(extra);
    blocks
}

/// Path-fallback prompt for transports that cannot inline files (headless).
pub(crate) async fn headless_prompt_text(text: &str, attachments: &[PromptAttachment]) -> String {
    let mut flags = Vec::with_capacity(attachments.len());
    for attachment in attachments {
        let missing = file_missing(&attachment.path).await;
        if missing {
            tracing::warn!(
                path = %attachment.path.display(),
                "attachment file missing; sending path fallback"
            );
        }
        flags.push((attachment, missing));
    }
    append_prompt_fallback(text, &flags)
}

async fn map_attachment(
    attachment: &PromptAttachment,
    caps: &PromptCapabilities,
    redactor: Option<&kas_domain::Redactor>,
) -> MappedAttachment {
    if wants_image(attachment, caps) {
        return map_image(attachment).await;
    }
    if wants_text(attachment, caps) {
        return map_text(attachment, redactor).await;
    }
    fallback_after_stat(attachment).await
}

fn wants_image(attachment: &PromptAttachment, caps: &PromptCapabilities) -> bool {
    caps.image && attachment.kind == AttachmentKind::Image && attachment.size <= IMAGE_MAX_BYTES
}

fn wants_text(attachment: &PromptAttachment, caps: &PromptCapabilities) -> bool {
    caps.embedded_context
        && attachment.kind == AttachmentKind::Text
        && attachment.size <= TEXT_MAX_BYTES
}

async fn map_image(attachment: &PromptAttachment) -> MappedAttachment {
    match tokio::fs::read(&attachment.path).await {
        Ok(bytes) if bytes_len(bytes.len()) <= IMAGE_MAX_BYTES => {
            MappedAttachment::Block(Box::new(ContentBlock::Image(ImageContent::new(
                STANDARD.encode(bytes),
                attachment.mime.clone(),
            ))))
        }
        Ok(_) => MappedAttachment::Fallback { missing: false },
        Err(err) => missing_fallback(attachment, &err),
    }
}

async fn map_text(
    attachment: &PromptAttachment,
    redactor: Option<&kas_domain::Redactor>,
) -> MappedAttachment {
    match tokio::fs::read(&attachment.path).await {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) if bytes_len(text.len()) <= TEXT_MAX_BYTES => {
                let text = match redactor {
                    Some(redactor) => redactor.redact(&text).into_owned(),
                    None => text,
                };
                MappedAttachment::Block(Box::new(ContentBlock::Resource(EmbeddedResource::new(
                    EmbeddedResourceResource::TextResourceContents(
                        TextResourceContents::new(text, file_uri(&attachment.path))
                            .mime_type(attachment.mime.clone()),
                    ),
                ))))
            }
            Ok(_) | Err(_) => MappedAttachment::Fallback { missing: false },
        },
        Err(err) => missing_fallback(attachment, &err),
    }
}

async fn fallback_after_stat(attachment: &PromptAttachment) -> MappedAttachment {
    MappedAttachment::Fallback {
        missing: file_missing(&attachment.path).await,
    }
}

fn missing_fallback(attachment: &PromptAttachment, err: &std::io::Error) -> MappedAttachment {
    tracing::warn!(
        path = %attachment.path.display(),
        error = %err,
        "attachment file missing; sending path fallback"
    );
    MappedAttachment::Fallback { missing: true }
}

async fn file_missing(path: &Path) -> bool {
    tokio::fs::metadata(path).await.is_err()
}

fn file_uri(path: &Path) -> String {
    url::Url::from_file_path(path).map_or_else(
        |()| format!("file://{}", path.display()),
        |uri| uri.to_string(),
    )
}

fn bytes_len(len: usize) -> u64 {
    u64::try_from(len).unwrap_or(u64::MAX)
}

#[cfg(test)]
#[path = "../tests/unit_prompt_blocks/mod.rs"]
mod tests;
