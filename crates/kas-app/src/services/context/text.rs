//! Pack item text: task card, record lines and token estimates.

use crate::services::memory::snippet;
use kas_domain::tokens;
use kas_domain::{PackItem, PackSection, PackSectionKind, PackSource, SearchKind, Sender, Task};

/// Builds a pack item whose token count is the estimate of `text`.
pub(super) fn pack_item(text: String, source: PackSource) -> PackItem {
    let tokens = tokens::estimate(&text);
    PackItem {
        text,
        tokens,
        source,
    }
}

/// Candidate section with `dropped = 0`; `fit_pack` fills the budget later.
pub(super) fn pack_section(kind: PackSectionKind, items: Vec<PackItem>) -> PackSection {
    let tokens = items.iter().map(|item| item.tokens).sum();
    PackSection {
        kind,
        items,
        tokens,
        dropped: 0,
    }
}

/// Task card: title, description, numbered steps, files and acceptance lines.
pub(super) fn task_card(task: &Task) -> String {
    let spec = task.spec();
    let mut lines = vec![task.title().as_str().to_owned()];
    if !spec.description.is_empty() {
        lines.push(spec.description.clone());
    }
    for (index, step) in spec.steps.iter().enumerate() {
        lines.push(format!("{}. {step}", index.saturating_add(1)));
    }
    for file in &spec.files {
        lines.push(format!("- {file}"));
    }
    for item in &spec.acceptance {
        lines.push(format!("- {item}"));
    }
    lines.join("\n")
}

/// Record line: `[kind] title — snippet`.
pub(super) fn record_line(kind: SearchKind, title: &str, body: &str) -> String {
    format!("[{}] {title} — {}", kind.label(), snippet(body))
}

/// Parent folder of a repo-relative path; empty when the path has no `/`.
pub(super) fn parent_folder(path: &str) -> String {
    path.rsplit_once('/')
        .map_or_else(String::new, |(dir, _)| dir.to_owned())
}

/// Dedupes folders while keeping first-seen order, then keeps at most `max`.
pub(super) fn unique_folders(paths: impl IntoIterator<Item = String>, max: usize) -> Vec<String> {
    let mut folders = Vec::new();
    for path in paths {
        let folder = parent_folder(&path);
        if folder.is_empty() || folders.iter().any(|seen| seen == &folder) {
            continue;
        }
        folders.push(folder);
        if folders.len() == max {
            break;
        }
    }
    folders
}

/// Short sender label used in message pack items.
pub(super) fn sender_label(from: &Sender) -> String {
    match from {
        Sender::Agent { id } => id.to_string(),
        Sender::User => "user".into(),
        Sender::System => "system".into(),
    }
}
