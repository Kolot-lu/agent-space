//! Short MCP text for merge-queue entries.

use kas_domain::{MergeEntry, MergeFailure, MergeStep};

/// Formats one project's queue, or a worker's slice of it.
#[must_use]
pub(super) fn format_merge_queue(entries: &[MergeEntry]) -> String {
    if entries.is_empty() {
        return "merge queue is empty".into();
    }
    entries
        .iter()
        .map(|entry| format_entry(entry, entries))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Formats one entry after retry or cancel.
#[must_use]
pub(super) fn format_entry(entry: &MergeEntry, all: &[MergeEntry]) -> String {
    format!(
        "{}: {} ({})",
        entry.repo_name(),
        step_text(entry, all),
        entry.id()
    )
}

fn step_text(entry: &MergeEntry, all: &[MergeEntry]) -> String {
    match entry.step() {
        MergeStep::Queued => format!("queued #{}", queue_position(entry, all)),
        MergeStep::Updating => "updating".into(),
        MergeStep::Checking { done, total, .. } => format!("running checks {done}/{total}"),
        MergeStep::Advancing => "merging".into(),
        MergeStep::Merged { .. } => "merged".into(),
        MergeStep::SentBack { reason } => format!("sent back: {}", reason_text(reason)),
        MergeStep::Blocked { reason } => format!("blocked: {}", reason_text(reason)),
        MergeStep::Cancelled => "cancelled".into(),
    }
}

fn queue_position(entry: &MergeEntry, all: &[MergeEntry]) -> u32 {
    let mut queued: Vec<&MergeEntry> = all
        .iter()
        .filter(|item| item.repo() == entry.repo() && matches!(item.step(), MergeStep::Queued))
        .collect();
    queued.sort_by(|left, right| {
        left.queued_at()
            .cmp(&right.queued_at())
            .then(left.repo_name().cmp(right.repo_name()))
            .then(left.id().cmp(&right.id()))
    });
    let index = queued
        .iter()
        .position(|item| item.id() == entry.id())
        .unwrap_or(0);
    u32::try_from(index.saturating_add(1)).unwrap_or(u32::MAX)
}

fn reason_text(reason: &MergeFailure) -> String {
    match reason {
        MergeFailure::CheckFailed { check, run } => {
            format!("check {check} failed (run {run})")
        }
        other => other.summary(),
    }
}
