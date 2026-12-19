//! Delivery digest formatting for unread mailbox messages.

use crate::services::append_path_fallback;
use crate::{AppResult, Deps};
use kas_domain::{Attachment, Message};
use std::path::{Path, PathBuf};

/// Maximum characters of each message body included in a delivery digest.
const DIGEST_BODY_CHARS: usize = 200;

pub(super) fn format_digest(messages: &[Message]) -> String {
    let mut lines = Vec::with_capacity(messages.len().saturating_add(1));
    lines.push("Unread mailbox messages:".to_owned());
    for message in messages {
        let body = truncate_chars(message.body(), DIGEST_BODY_CHARS);
        lines.push(format!("- {}: {}", message.subject(), body));
    }
    lines.join("\n")
}

/// Digest plus path-fallback lines for attachments carried by `messages`.
pub(super) async fn format_digest_with_files(
    deps: &Deps,
    messages: &[Message],
) -> AppResult<String> {
    let digest = format_digest(messages);
    let files = load_digest_files(deps, messages).await;
    if files.is_empty() {
        return Ok(digest);
    }
    let refs: Vec<(Attachment, &Path, bool)> = files
        .iter()
        .map(|(attachment, path)| (attachment.clone(), path.as_path(), false))
        .collect();
    Ok(append_path_fallback(&digest, &refs))
}

async fn load_digest_files(deps: &Deps, messages: &[Message]) -> Vec<(Attachment, PathBuf)> {
    let mut files = Vec::new();
    for message in messages {
        for id in message.attachments() {
            let Ok(Some(attachment)) = deps.attachments.get(*id).await else {
                continue;
            };
            let path = deps.attachment_files.path(
                attachment.project(),
                attachment.sha256(),
                attachment.name(),
            );
            files.push((attachment, path));
        }
    }
    files
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut truncated = text.chars().take(max_chars).collect::<String>();
    if text.chars().count() > max_chars {
        truncated.push('…');
    }
    truncated
}
