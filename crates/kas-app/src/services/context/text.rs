//! Pack item text: task card, record lines and token estimates.

use crate::services::memory::snippet;
use kas_domain::tokens;
use kas_domain::{
    ChunkSource, PackItem, PackSection, PackSectionKind, PackSource, Project, RepoPath, RuleScope,
    SearchHit, SearchKind, SearchMode, Sender, SummaryView, Symbol, Task, format_repo_path,
};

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

/// Code-map line for a pack, with `name:path` when the project has several repos.
pub(super) fn pack_symbol_line(project: &Project, symbol: &Symbol) -> String {
    let path = match symbol.repo {
        Some(repo) => format_repo_path(
            project,
            &RepoPath {
                repo,
                path: symbol.path.clone(),
            },
        ),
        None => symbol.path.clone(),
    };
    format!(
        "{}:{} {} {}",
        path,
        symbol.line_start,
        symbol.kind.label(),
        symbol.signature
    )
}

/// Summary text, marked stale when the tree hash no longer matches.
pub(super) fn summary_pack_item(view: SummaryView, path: &str) -> PackItem {
    let mut text = view.summary.text;
    if view.stale {
        text.push_str(" (stale)");
    }
    pack_item(
        text,
        PackSource::Summary {
            path: path.to_owned(),
        },
    )
}

/// Path of a search hit, if the hit names a file.
pub(super) fn hit_path(hit: &SearchHit) -> Option<String> {
    if let Some(path) = &hit.path {
        return Some(path.clone());
    }
    match &hit.source {
        ChunkSource::Symbol { path, .. } => Some(path.clone()),
        ChunkSource::Record(_) | ChunkSource::Summary { .. } | ChunkSource::Plan(_) => None,
    }
}

/// Rule line for the pack Rules section.
pub(super) fn rule_item_text(title: &str, scope: &RuleScope) -> String {
    if matches!(scope, RuleScope::Project) {
        format!("- {title}")
    } else {
        format!("- {title} ({scope})")
    }
}

/// Records the keyword-only search note once.
pub(super) fn note_keyword_only(mode: SearchMode, notes: &mut Vec<String>) {
    const KEYWORD_ONLY_NOTE: &str = "keyword-only search";
    if mode == SearchMode::KeywordOnly && !notes.iter().any(|note| note == KEYWORD_ONLY_NOTE) {
        notes.push(KEYWORD_ONLY_NOTE.to_owned());
    }
}

/// Short sender label used in message pack items.
pub(super) fn sender_label(from: &Sender) -> String {
    match from {
        Sender::Agent { id } => id.to_string(),
        Sender::User => "user".into(),
        Sender::System => "system".into(),
    }
}
