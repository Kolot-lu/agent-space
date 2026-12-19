//! Path-fallback lines appended to a prompt when the agent must open files itself.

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
    if files.is_empty() {
        return text.to_owned();
    }
    let mut out = text.to_owned();
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    out.push_str(HEADER);
    for (attachment, path, missing) in files {
        out.push('\n');
        out.push_str(&fallback_line(attachment, path, *missing));
    }
    out
}

fn fallback_line(attachment: &Attachment, path: &Path, missing: bool) -> String {
    let missing_mark = if missing { " (file missing)" } else { "" };
    format!(
        "- {} ({}, {}, {}){missing_mark}",
        path.display(),
        attachment.name(),
        attachment.mime(),
        format_human_size(attachment.size())
    )
}
