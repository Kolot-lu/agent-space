//! Storage report and cleanup DTOs.

use kas_app::{BuildOutput as AppBuildOutput, DiskLevel as AppDiskLevel, LastAutoCleanup};
use kas_domain::{
    CleanupOutcome as AppOutcome, CleanupRequest as AppRequest, KeepReason as AppReason,
    StorageClass as AppClass, StorageItem as AppItem, StorageItemId, StorageItemKind as AppKind,
    StorageReport as AppReport,
};
use kas_protocol::{
    AutoCleanup, BuildOutput, CleanupAll, CleanupOutcome, CleanupRequest, DiskLevel, KeepReason,
    KeptItem, StorageClass, StorageDisk, StorageItem, StorageItemKind, StorageReport,
};

use super::ids::{agent_id_out, project_id_out};
use super::time::unix_millis;

/// Maps a domain storage report onto the wire DTO.
#[must_use]
pub(crate) fn storage_report(
    report: &AppReport,
    build_output: BuildOutput,
    disk: StorageDisk,
    last_auto_cleanup: Option<LastAutoCleanup>,
) -> StorageReport {
    StorageReport {
        project_id: project_id_out(report.project),
        root: report.root.to_string_lossy().into_owned(),
        total_bytes: report.total_bytes,
        free_bytes: report.free_bytes,
        auto_bytes: report.auto_bytes,
        keep_bytes: report.keep_bytes,
        items: report.items.iter().map(storage_item).collect(),
        scanned_at: unix_millis(report.scanned_at),
        volume_free_bytes: report.volume_free_bytes,
        volume_total_bytes: report.volume_total_bytes,
        scanning: report.scanning,
        disk,
        build_output: Some(build_output),
        last_auto_cleanup: last_auto_cleanup.map(auto_cleanup),
    }
}

/// Maps the build output figures onto the wire DTO.
#[must_use]
pub(crate) fn build_output(output: AppBuildOutput) -> BuildOutput {
    BuildOutput {
        bytes: output.bytes,
        device_bytes: output.device_bytes,
        budget_bytes: output.budget_bytes,
        budget_is_default: output.budget_is_default,
        last_freed: output.last_freed.map(auto_cleanup),
    }
}

/// Maps a sampled disk level, free percent and needed bytes onto the wire DTO.
#[must_use]
pub(crate) fn storage_disk(
    level: AppDiskLevel,
    free_percent: u8,
    needed_bytes: u64,
) -> StorageDisk {
    StorageDisk {
        level: disk_level(level),
        free_percent,
        needed_bytes,
    }
}

/// Parses a wire storage item id.
///
/// # Errors
/// Returns a domain error when `raw` is not a UUID.
pub(crate) fn storage_item_id_in(raw: &str) -> Result<StorageItemId, kas_domain::DomainError> {
    parse_item_id(raw)
}

/// Maps a wire cleanup request onto the domain type.
///
/// # Errors
/// Returns a domain error when an item id is not a UUID.
pub(crate) fn cleanup_request_in(
    request: &CleanupRequest,
) -> Result<AppRequest, kas_domain::DomainError> {
    match request {
        CleanupRequest::Item { item } => Ok(AppRequest::Item(parse_item_id(item)?)),
        CleanupRequest::All(CleanupAll::AllFree) => Ok(AppRequest::AllFree),
        CleanupRequest::All(CleanupAll::AllFreeAndAuto) => Ok(AppRequest::AllFreeAndAuto),
    }
}

/// Maps a domain cleanup outcome onto the wire DTO.
#[must_use]
pub(crate) fn cleanup_outcome(outcome: &AppOutcome) -> CleanupOutcome {
    CleanupOutcome {
        removed: outcome.removed.iter().map(ToString::to_string).collect(),
        freed_bytes: outcome.freed_bytes,
        kept: outcome
            .kept
            .iter()
            .map(|(id, reason)| KeptItem {
                id: id.to_string(),
                reason: keep_reason(*reason),
            })
            .collect(),
        needs_approval: outcome
            .needs_approval
            .iter()
            .map(ToString::to_string)
            .collect(),
    }
}

fn storage_item(item: &AppItem) -> StorageItem {
    StorageItem {
        id: item.id.to_string(),
        project_id: project_id_out(item.project),
        kind: item_kind(item.kind),
        rel_path: item.rel_path.clone(),
        bytes: item.bytes,
        class: storage_class(&item.class),
        agent: item.agent.map(agent_id_out),
        approval_requested_by: item.approval_requested_by.map(agent_id_out),
        modified_at: unix_millis(item.modified_at),
        children: item.children.iter().map(storage_item).collect(),
    }
}

fn storage_class(class: &AppClass) -> StorageClass {
    match class {
        AppClass::Free => StorageClass::Free,
        AppClass::Auto { since } => StorageClass::Auto {
            since: unix_millis(*since),
        },
        AppClass::Keep { reason } => StorageClass::Keep {
            reason: keep_reason(*reason),
        },
    }
}

fn keep_reason(reason: AppReason) -> KeepReason {
    match reason {
        AppReason::AgentAttached => KeepReason::AgentAttached,
        AppReason::Uncommitted => KeepReason::Uncommitted,
        AppReason::Unmerged => KeepReason::Unmerged,
        AppReason::InUse => KeepReason::InUse,
        AppReason::Recent => KeepReason::Recent,
    }
}

fn item_kind(kind: AppKind) -> StorageItemKind {
    match kind {
        AppKind::Worktree => StorageItemKind::Worktree,
        AppKind::Cache => StorageItemKind::Cache,
        AppKind::Temp => StorageItemKind::Temp,
        AppKind::Artifact => StorageItemKind::Artifact,
        AppKind::Other => StorageItemKind::Other,
    }
}

fn parse_item_id(raw: &str) -> Result<StorageItemId, kas_domain::DomainError> {
    raw.parse()
}

fn disk_level(level: AppDiskLevel) -> DiskLevel {
    match level {
        AppDiskLevel::Ok => DiskLevel::Ok,
        AppDiskLevel::Warn => DiskLevel::Warn,
        AppDiskLevel::Pause => DiskLevel::Pause,
    }
}

fn auto_cleanup(last: LastAutoCleanup) -> AutoCleanup {
    AutoCleanup {
        at: unix_millis(last.at),
        freed_bytes: last.freed_bytes,
    }
}
