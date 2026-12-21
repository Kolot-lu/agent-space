//! Storage report, cleanup and workspace formatting.

use kas_app::SyncOutcome;
use kas_domain::{CleanupOutcome, KeepReason, StorageClass, StorageItem, StorageReport};
use time::OffsetDateTime;

const TOP_ITEMS: usize = 10;

/// Short `get_storage` text: totals, volume and the largest items.
#[must_use]
pub(crate) fn format_storage_report(report: &StorageReport, now: OffsetDateTime) -> String {
    let mut lines = vec![format!(
        "total={} free={} auto={} keep={} volume_free={} scanning={}",
        report.total_bytes,
        report.free_bytes,
        report.auto_bytes,
        report.keep_bytes,
        report.volume_free_bytes,
        report.scanning
    )];
    let mut items = flatten(&report.items);
    items.sort_by_key(|item| std::cmp::Reverse(item.bytes));
    for item in items.into_iter().take(TOP_ITEMS) {
        lines.push(format_item(item, now));
    }
    lines.join("\n")
}

/// Lists removed, kept and sent-for-approval items plus freed bytes.
#[must_use]
pub(crate) fn format_cleanup_outcome(outcome: &CleanupOutcome) -> String {
    format!(
        "removed=[{}] kept=[{}] needs_approval=[{}] freed_bytes={}",
        join_ids(&outcome.removed),
        outcome
            .kept
            .iter()
            .map(|(id, reason)| format!("{id}:{}", keep_reason(*reason)))
            .collect::<Vec<_>>()
            .join(","),
        join_ids(&outcome.needs_approval),
        outcome.freed_bytes
    )
}

/// One line per [`SyncOutcome`].
#[must_use]
pub(crate) fn format_sync_outcome(outcome: SyncOutcome) -> String {
    match outcome {
        SyncOutcome::UpToDate => "up_to_date".into(),
        SyncOutcome::FastForwarded { commits } => format!("fast_forwarded commits={commits}"),
        SyncOutcome::Diverged { ahead, behind } => {
            format!("diverged ahead={ahead} behind={behind}")
        }
        SyncOutcome::Dirty => "dirty".into(),
    }
}

/// One line per repo sync outcome: `backend: up_to_date`.
#[must_use]
pub(crate) fn format_repo_sync(outcomes: &[kas_app::RepoSyncOutcome]) -> String {
    outcomes
        .iter()
        .map(|item| format!("{}: {}", item.name, format_sync_outcome(item.outcome)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// One line per released checkout: `released backend /path`.
#[must_use]
pub(crate) fn format_released(items: &[kas_app::ReleasedCheckout]) -> String {
    if items.is_empty() {
        return "workspace released".into();
    }
    items
        .iter()
        .map(|item| format!("released {} {}", item.name, item.path.display()))
        .collect::<Vec<_>>()
        .join("\n")
}

fn format_item(item: &StorageItem, now: OffsetDateTime) -> String {
    let mut line = format!(
        "{} {} {} {} age={}",
        item.id,
        item.rel_path,
        class_label(&item.class),
        item.bytes,
        age_label(item.modified_at, now)
    );
    if item.approval_requested_by.is_some() {
        line.push_str(" (waiting for user approval)");
    }
    line
}

fn class_label(class: &StorageClass) -> String {
    match class {
        StorageClass::Free => "free".into(),
        StorageClass::Auto { .. } => "auto".into(),
        StorageClass::Keep { reason } => format!("keep:{}", keep_reason(*reason)),
    }
}

fn keep_reason(reason: KeepReason) -> &'static str {
    match reason {
        KeepReason::AgentAttached => "agent_attached",
        KeepReason::Uncommitted => "uncommitted",
        KeepReason::Unmerged => "unmerged",
        KeepReason::InUse => "in_use",
        KeepReason::Recent => "recent",
    }
}

fn age_label(modified_at: OffsetDateTime, now: OffsetDateTime) -> String {
    let secs = (now - modified_at).whole_seconds().max(0);
    if secs < 3600 {
        format!("{secs}s")
    } else if secs < 86_400 {
        format!("{}h", secs / 3600)
    } else {
        format!("{}d", secs / 86_400)
    }
}

fn flatten(items: &[StorageItem]) -> Vec<&StorageItem> {
    let mut out = Vec::new();
    for item in items {
        out.push(item);
        out.extend(flatten(&item.children));
    }
    out
}

fn join_ids(ids: &[kas_domain::StorageItemId]) -> String {
    ids.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",")
}
