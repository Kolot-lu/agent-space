//! Feed summary text for a stored changeset.

use kas_domain::{ChangeItem, ItemStatus};
use std::fmt::Write;

const FEED_TEXT_MAX_CHARS: usize = 500;

/// Counts of item statuses used in the feed line.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct StatusCounts {
    /// Items currently Applied.
    pub applied: u32,
    /// Items still Pending.
    pub waiting: u32,
    /// Items currently Failed.
    pub failed: u32,
    /// Items currently Rejected.
    pub rejected: u32,
    /// Items currently Undone.
    pub undone: u32,
}

/// Builds `settings: <reason> — N applied, M waiting for approval` plus optional tails.
#[must_use]
pub(super) fn summary_line(reason: &str, counts: StatusCounts) -> String {
    let mut text = format!(
        "settings: {reason} — {} applied, {} waiting for approval",
        counts.applied, counts.waiting
    );
    append_count(&mut text, counts.failed, "failed");
    append_count(&mut text, counts.rejected, "rejected");
    append_count(&mut text, counts.undone, "undone");
    clip_feed_text(text)
}

/// Tallies item statuses on a changeset.
#[must_use]
pub(super) fn count_statuses(items: &[ChangeItem]) -> StatusCounts {
    let mut counts = StatusCounts::default();
    for item in items {
        match item.status() {
            ItemStatus::Pending => counts.waiting = counts.waiting.saturating_add(1),
            ItemStatus::Applied => counts.applied = counts.applied.saturating_add(1),
            ItemStatus::Failed { .. } => counts.failed = counts.failed.saturating_add(1),
            ItemStatus::Rejected => counts.rejected = counts.rejected.saturating_add(1),
            ItemStatus::Undone => counts.undone = counts.undone.saturating_add(1),
        }
    }
    counts
}

fn append_count(text: &mut String, count: u32, label: &str) {
    if count > 0 {
        let _ = write!(text, ", {count} {label}");
    }
}

fn clip_feed_text(text: String) -> String {
    if text.chars().count() <= FEED_TEXT_MAX_CHARS {
        return text;
    }
    text.chars().take(FEED_TEXT_MAX_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::{StatusCounts, summary_line};

    #[test]
    fn summary_omits_zero_tails() {
        let line = summary_line(
            "roles",
            StatusCounts {
                applied: 3,
                waiting: 2,
                ..StatusCounts::default()
            },
        );
        assert_eq!(line, "settings: roles — 3 applied, 2 waiting for approval");
    }

    #[test]
    fn summary_adds_nonzero_tails() {
        let line = summary_line(
            "import",
            StatusCounts {
                applied: 1,
                waiting: 0,
                failed: 2,
                rejected: 1,
                undone: 4,
            },
        );
        assert_eq!(
            line,
            "settings: import — 1 applied, 0 waiting for approval, 2 failed, 1 rejected, 4 undone"
        );
    }
}
