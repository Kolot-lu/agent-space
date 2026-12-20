//! Coordinator mailbox body and one-line feed digest for a report.

use kas_domain::{Report, ReportOutcome};

/// Formats the stored report as the coordinator `task-report` body.
#[must_use]
pub(super) fn coordinator_body(report: &Report) -> String {
    let mut body = report.summary().to_owned();
    if !report.files_changed().is_empty() {
        body.push_str("\nfiles: ");
        body.push_str(&report.files_changed().join(", "));
    }
    if !report.learnings().is_empty() {
        body.push_str("\nlearnings: ");
        body.push_str(&report.learnings().join("; "));
    }
    if let Some(blockers) = report.blockers() {
        body.push_str("\nblockers: ");
        body.push_str(blockers);
    }
    body
}

/// One-line feed digest, truncated to the feed text cap.
#[must_use]
pub(super) fn feed_digest(report: &Report) -> String {
    let label = match report.outcome() {
        ReportOutcome::Completed => "completed",
        ReportOutcome::Blocked => "blocked",
        ReportOutcome::Failed => "failed",
        ReportOutcome::Crashed => "crashed",
    };
    let first = report.summary().lines().next().unwrap_or("").trim();
    let digest = format!("{label}: {first}");
    truncate_chars(&digest, 500)
}

fn truncate_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    text.chars().take(max).collect()
}
