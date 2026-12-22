//! Short plain text for forge links: PR number, state, CI, blocked reason, open fix tasks.

use kas_domain::{CiState, ForgeLink, ForgeLinkKind, PrState, RepoId, TaskId};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

/// What the text needs besides the links themselves.
pub(crate) struct ForgeNames {
    /// Repository display names.
    pub(crate) repos: HashMap<RepoId, String>,
    /// Tasks that are not Done yet (fix tasks still open).
    pub(crate) open_tasks: HashSet<TaskId>,
}

/// The coordinator's status text: one line per pull request and issue.
#[must_use]
pub(crate) fn format_forge_status(header: &str, links: &[ForgeLink], names: &ForgeNames) -> String {
    let rows = tracked_lines(links, names, true);
    if rows.is_empty() {
        return format!("{header}\nno pull requests or issues yet");
    }
    format!("{header}\n{}", rows.join("\n"))
}

/// Links of one task for the worker's task text; `None` when it has no pull request or issue.
#[must_use]
pub(crate) fn format_task_links(links: &[ForgeLink], names: &ForgeNames) -> Option<String> {
    let rows = tracked_lines(links, names, false);
    if rows.is_empty() {
        None
    } else {
        Some(format!("  links: {}", rows.join("; ")))
    }
}

fn tracked_lines(links: &[ForgeLink], names: &ForgeNames, with_task: bool) -> Vec<String> {
    links
        .iter()
        .filter_map(|link| {
            let what = match link.kind() {
                ForgeLinkKind::PullRequest { .. } => "PR",
                ForgeLinkKind::Issue => "issue",
                ForgeLinkKind::Thread { .. } | ForgeLinkKind::CiFailure { .. } => return None,
            };
            Some(line(link, what, links, names, with_task))
        })
        .collect()
}

fn line(
    link: &ForgeLink,
    what: &str,
    all: &[ForgeLink],
    names: &ForgeNames,
    with_task: bool,
) -> String {
    let repo = names.repos.get(&link.repo()).map_or("?", String::as_str);
    let mut text = format!(
        "{what} #{} {repo}: {}",
        link.number(),
        state_text(link.state())
    );
    if what == "PR" {
        let _ = write!(text, ", {}", ci_text(link.ci()));
    }
    if with_task {
        let _ = write!(text, ", task {}", link.task());
    }
    if let Some(reason) = link.blocked() {
        let _ = write!(text, ", blocked: {reason}");
    }
    let fixes = open_fix_tasks(link, all, names);
    if !fixes.is_empty() {
        let _ = write!(text, ", open fix tasks: {}", fixes.join(", "));
    }
    text
}

fn open_fix_tasks(pr: &ForgeLink, all: &[ForgeLink], names: &ForgeNames) -> Vec<String> {
    if !matches!(pr.kind(), ForgeLinkKind::PullRequest { .. }) {
        return Vec::new();
    }
    all.iter()
        .filter(|item| item.repo() == pr.repo() && names.open_tasks.contains(&item.task()))
        .filter(|item| match item.kind() {
            ForgeLinkKind::Thread { pr: number, .. }
            | ForgeLinkKind::CiFailure { pr: number, .. } => *number == pr.number(),
            _ => false,
        })
        .map(|item| item.task().to_string())
        .collect()
}

const fn state_text(state: PrState) -> &'static str {
    match state {
        PrState::Open => "open",
        PrState::Merged => "merged",
        PrState::Closed => "closed",
    }
}

fn ci_text(ci: &CiState) -> String {
    match ci {
        CiState::None => "no CI".into(),
        CiState::Pending => "CI running".into(),
        CiState::Success => "CI passing".into(),
        CiState::Failure { checks } => format!("CI failed ({})", checks.join(", ")),
    }
}
