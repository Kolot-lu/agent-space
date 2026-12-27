//! Delivery digest formatting for unread mailbox messages.

use crate::services::append_path_fallback;
use crate::{AppResult, Deps};
use kas_domain::{Attachment, Message, MessageKind, Sender};
use std::path::{Path, PathBuf};

/// Maximum characters of each message body included in a delivery digest.
const DIGEST_BODY_CHARS: usize = 200;

/// Largest text, in bytes, that one reply carrying mail to an agent holds before it pages.
/// A delivery keeps answers and system notes whole until their bodies add up to this.
pub const MESSAGE_REPLY_CAP: usize = 16 * 1024;

/// Whether the subject only repeats the start of the body, so printing both says it twice.
#[must_use]
pub fn subject_repeats_body(message: &Message) -> bool {
    let subject = message.subject().trim_end_matches(['…', ' ']);
    !subject.is_empty() && message.body().trim_start().starts_with(subject)
}

pub(super) fn format_digest(messages: &[Message]) -> String {
    let mut lines = Vec::with_capacity(messages.len().saturating_add(1));
    lines.push("Unread mailbox messages:".to_owned());
    let mut used = 0_usize;
    for message in messages {
        let body = digest_body(message, MESSAGE_REPLY_CAP.saturating_sub(used));
        used = used.saturating_add(body.len());
        if subject_repeats_body(message) {
            lines.push(format!("- {body}"));
        } else {
            lines.push(format!("- {}: {body}", message.subject()));
        }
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

/// The body as delivered: an answer or a system note in full, other mail short. `room` is
/// what is left of the delivery's cap: once a whole body no longer fits it is cut short too,
/// except the first, which is cut at the cap. A cut body names the call that returns the rest.
fn digest_body(message: &Message, room: usize) -> String {
    let body = message.body();
    let short = || body.chars().take(DIGEST_BODY_CHARS).collect();
    let shown = if !delivered_whole(message) {
        short()
    } else if body.len() <= room {
        body.to_owned()
    } else if room == MESSAGE_REPLY_CAP {
        kas_domain::truncate_bytes(body, MESSAGE_REPLY_CAP)
    } else {
        short()
    };
    if shown.len() == body.len() {
        return shown;
    }
    format!("{shown}… (full text: read_inbox id={})", message.id())
}

/// System notes are bounded where they are built and meant to be read at once.
fn delivered_whole(message: &Message) -> bool {
    match message.kind() {
        MessageKind::Answer => true,
        MessageKind::Note => *message.from() == Sender::System,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::{MESSAGE_REPLY_CAP, format_digest};
    use kas_domain::{Message, MessageId, MessageKind, ProjectId, Recipient, Sender};
    use time::OffsetDateTime;
    use uuid::Uuid;

    fn message(kind: MessageKind, subject: &str, body: &str) -> Message {
        Message::new(
            MessageId::from_uuid(Uuid::nil()),
            ProjectId::from_uuid(Uuid::nil()),
            Sender::User,
            Recipient::Broadcast,
            kind,
            subject.to_owned(),
            body.to_owned(),
            None,
            OffsetDateTime::UNIX_EPOCH,
        )
        .expect("message")
    }

    #[test]
    fn a_cut_note_names_the_call_that_returns_the_rest() {
        let body = "n".repeat(3000);
        let digest = format_digest(&[message(MessageKind::Note, "progress", &body)]);
        assert!(digest.len() < 400, "{digest}");
        let hint = format!("(full text: read_inbox id={})", Uuid::nil());
        assert!(digest.ends_with(&hint), "{digest}");
    }

    #[test]
    fn an_answer_is_delivered_whole_up_to_the_cap() {
        let body = "a".repeat(3000);
        let digest = format_digest(&[message(MessageKind::Answer, "answer", &body)]);
        assert!(digest.ends_with(&body), "{digest}");

        let long = "a".repeat(MESSAGE_REPLY_CAP + 1);
        let digest = format_digest(&[message(MessageKind::Answer, "answer", &long)]);
        assert!(digest.contains("full text: read_inbox id="));
    }

    #[test]
    fn a_subject_that_repeats_the_body_is_printed_once() {
        let note = message(
            MessageKind::Note,
            "cargo test -p kas…",
            "cargo test -p kas-app exited 0",
        );
        let digest = format_digest(&[note]);
        assert!(
            digest.ends_with("- cargo test -p kas-app exited 0"),
            "{digest}"
        );
    }

    #[test]
    fn a_batch_over_the_cap_is_shortened_with_hints() {
        let note = |tag: &str| {
            let body = tag.repeat(MESSAGE_REPLY_CAP / 4 * 3);
            message(MessageKind::Answer, tag, &body)
        };
        let digest = format_digest(&[note("a"), note("b")]);
        assert!(digest.len() < MESSAGE_REPLY_CAP, "{}", digest.len());
        assert!(digest.contains(&"a".repeat(MESSAGE_REPLY_CAP / 4 * 3)));
        assert_eq!(digest.matches("full text: read_inbox id=").count(), 1);
    }
}
