//! App backup types → protocol DTOs.

use kas_app::{
    BackupInfo as AppInfo, BackupList as AppList, BackupReason as AppReason,
    RestoreOutcome as AppRestore,
};
use kas_protocol::{BackupInfo, BackupList, BackupReason, RestoreOutcome};

pub(crate) fn backup_reason(reason: AppReason) -> BackupReason {
    match reason {
        AppReason::Daily => BackupReason::Daily,
        AppReason::Manual => BackupReason::Manual,
        AppReason::BeforeMigration => BackupReason::BeforeMigration,
        AppReason::BeforeRestore => BackupReason::BeforeRestore,
        AppReason::BeforeUpdate => BackupReason::BeforeUpdate,
    }
}

pub(crate) fn backup_info(info: &AppInfo) -> BackupInfo {
    BackupInfo {
        name: info.name.clone(),
        reason: backup_reason(info.reason),
        created_at: info.created_at,
        size_bytes: info.size_bytes,
        schema_version: info.schema_version,
        compatible: info.compatible,
    }
}

pub(crate) fn backup_list(list: &AppList) -> BackupList {
    BackupList {
        items: list.items.iter().map(backup_info).collect(),
        data_dir: list.data_dir.clone(),
        db_size_bytes: list.db_size_bytes,
        keep_daily: list.keep_daily,
    }
}

pub(crate) fn restore_outcome(outcome: &AppRestore) -> RestoreOutcome {
    RestoreOutcome {
        restart_required: outcome.restart_required,
    }
}
