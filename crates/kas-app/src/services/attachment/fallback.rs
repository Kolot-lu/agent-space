//! Path-fallback lines appended to a prompt when the agent must open files itself.

use crate::ports::PromptAttachment;
use kas_domain::Attachment;
use std::path::Path;

const HEADER: &str = "Attached files (open them with your file tools):";

/// Formats a byte count as a short human-readable size.
#[must_use]
pub(super) fn format_human_size(size: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = 1024 * 1024;
    if size < KIB {
        format!("{size} B")
    } else if size < MIB {
        format!("{} KB", size / KIB)
    } else {
        format!("{} MB", size / MIB)
    }
}

/// Appends the contract path-fallback block for `files` to `text`.
///
/// Each item is `(attachment, absolute path, missing)`. Missing files keep the path and add
/// ` (file missing)`.
#[must_use]
pub(crate) fn append_path_fallback(text: &str, files: &[(Attachment, &Path, bool)]) -> String {
    append_fallback_block(
        text,
        files.iter().map(|(attachment, path, missing)| {
            fallback_line(
                attachment.name(),
                attachment.mime(),
                attachment.size(),
                path,
                *missing,
            )
        }),
    )
}

/// Appends path-fallback lines for prompt attachments that were not sent as content blocks.
///
/// Each item is `(attachment, missing)`. Missing files keep the path and add ` (file missing)`.
/// Empty `items` returns `text` unchanged.
#[must_use]
pub fn append_prompt_fallback(text: &str, items: &[(&PromptAttachment, bool)]) -> String {
    append_fallback_block(
        text,
        items.iter().map(|(attachment, missing)| {
            fallback_line(
                &attachment.name,
                &attachment.mime,
                attachment.size,
                &attachment.path,
                *missing,
            )
        }),
    )
}

fn append_fallback_block(text: &str, lines: impl IntoIterator<Item = String>) -> String {
    let mut lines = lines.into_iter();
    let Some(first) = lines.next() else {
        return text.to_owned();
    };
    let mut out = text.to_owned();
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    out.push_str(HEADER);
    out.push('\n');
    out.push_str(&first);
    for line in lines {
        out.push('\n');
        out.push_str(&line);
    }
    out
}

fn fallback_line(name: &str, mime: &str, size: u64, path: &Path, missing: bool) -> String {
    let missing_mark = if missing { " (file missing)" } else { "" };
    format!(
        "- {} ({}, {}, {}){missing_mark}",
        path.display(),
        name,
        mime,
        format_human_size(size)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use kas_domain::{AttachmentId, AttachmentKind};
    use std::path::PathBuf;
    use uuid::Uuid;

    fn prompt_file(name: &str, mime: &str, size: u64, path: &str) -> PromptAttachment {
        PromptAttachment {
            id: AttachmentId::from_uuid(Uuid::nil()),
            name: name.to_owned(),
            mime: mime.to_owned(),
            kind: AttachmentKind::from_mime(mime),
            size,
            path: PathBuf::from(path),
        }
    }

    #[test]
    fn append_prompt_fallback_exact_text_sizes_and_missing() {
        let shot = prompt_file("shot.png", "image/png", 512, "files/shot.png");
        let notes = prompt_file("notes.txt", "text/plain", 12 * 1024, "files/notes.txt");
        let dump = prompt_file(
            "dump.bin",
            "application/octet-stream",
            2 * 1024 * 1024,
            "files/dump.bin",
        );
        let text = append_prompt_fallback(
            "see these",
            &[(&shot, false), (&notes, true), (&dump, false)],
        );
        assert_eq!(
            text,
            "see these\n\n\
             Attached files (open them with your file tools):\n\
             - files/shot.png (shot.png, image/png, 512 B)\n\
             - files/notes.txt (notes.txt, text/plain, 12 KB) (file missing)\n\
             - files/dump.bin (dump.bin, application/octet-stream, 2 MB)"
        );
    }

    #[test]
    fn append_prompt_fallback_empty_items_keeps_text() {
        assert_eq!(append_prompt_fallback("plain", &[]), "plain");
    }
}
