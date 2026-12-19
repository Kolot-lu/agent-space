//! Short mailbox/tool text for one stored attachment.

use kas_domain::Attachment;

/// One attachment as `id · name · mime · size · absolute path`.
#[must_use]
pub(crate) fn format_attachment(attachment: &Attachment, path: &str) -> String {
    format!(
        "{} · {} · {} · {} · {path}",
        attachment.id(),
        attachment.name(),
        attachment.mime(),
        attachment.size()
    )
}
