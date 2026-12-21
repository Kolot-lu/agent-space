//! Short mailbox/tool text for one stored attachment.

use kas_app::{UnpackedAttachment, format_human_size};
use kas_domain::Attachment;
use std::fmt::Write;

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

/// Text for [`kas_app::AttachmentService::unpack`].
#[must_use]
pub(crate) fn format_unpacked(result: &UnpackedAttachment) -> String {
    let name = result.attachment.name();
    let dir = result.dir.display();
    let Some(summary) = &result.summary else {
        return format!("already unpacked {name} → {dir}");
    };
    let mut text = format!(
        "unpacked {name} → {dir}\nfiles={} dirs={} size={}",
        summary.files,
        summary.dirs,
        format_human_size(summary.bytes)
    );
    if !summary.skipped.is_empty() {
        let shown: Vec<&str> = summary.skipped.iter().take(5).map(String::as_str).collect();
        let ellipsis = if summary.skipped.len() > 5 {
            " …"
        } else {
            ""
        };
        let _ = write!(
            text,
            " skipped={}: {}{ellipsis}",
            summary.skipped.len(),
            shown.join(", ")
        );
    }
    text
}
