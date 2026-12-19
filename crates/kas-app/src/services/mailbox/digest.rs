//! Delivery digest formatting for unread mailbox messages.

use kas_domain::Message;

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

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut truncated = text.chars().take(max_chars).collect::<String>();
    if text.chars().count() > max_chars {
        truncated.push('…');
    }
    truncated
}
