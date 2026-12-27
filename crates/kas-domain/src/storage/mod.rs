//! Managed project storage zone: item kinds, classes, cleanup requests and pure class rules.

mod budget;
mod class;
mod types;

pub use budget::{build_total_target, default_build_budget, free_target, low_free_line};
pub use class::{
    ARTIFACT_FREE_AFTER, AUTO_REMOVE_AFTER, CACHE_DIR_NAMES, ClassHint, classify_artifact,
    classify_cache, classify_other, classify_temp, classify_worktree, is_cache_dir_name,
    is_dependency_dir_name,
};
pub use types::{
    Actor, CleanupOutcome, CleanupRequest, KeepReason, StorageClass, StorageItem, StorageItemId,
    StorageItemKind, StorageMark, StorageReport,
};
