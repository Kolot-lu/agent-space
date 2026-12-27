//! Pure storage class rules. No I/O.

use super::{KeepReason, StorageClass};
use time::{Duration, OffsetDateTime};

/// Rebuildable directory names reported as [`super::StorageItemKind::Cache`] children of a worktree.
pub const CACHE_DIR_NAMES: &[&str] = &[
    "target",
    "node_modules",
    ".venv",
    "venv",
    "build",
    "dist",
    ".next",
    ".gradle",
    ".nsh",
    "__pycache__",
];

/// Whether a cache directory holds installed dependencies rather than compiler output.
#[must_use]
pub fn is_dependency_dir_name(name: &str) -> bool {
    matches!(name, "node_modules" | ".venv" | "venv")
}

/// Age after which a clean, merged, unattached worktree may be removed automatically.
pub const AUTO_REMOVE_AFTER: Duration = Duration::hours(24);

/// Age after which a [`super::StorageItemKind::Artifact`] becomes [`StorageClass::Free`].
pub const ARTIFACT_FREE_AFTER: Duration = Duration::days(7);

/// Class before the Auto timer is applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassHint {
    /// Safe to delete.
    Free,
    /// Eligible for automatic removal once the stored timer is old enough.
    Auto,
    /// Retained for `reason`.
    Keep(KeepReason),
}

impl ClassHint {
    /// Turns a hint into a [`StorageClass`], using `auto_since` or `now` for [`ClassHint::Auto`].
    #[must_use]
    pub fn into_class(
        self,
        auto_since: Option<OffsetDateTime>,
        now: OffsetDateTime,
    ) -> StorageClass {
        match self {
            Self::Free => StorageClass::Free,
            Self::Keep(reason) => StorageClass::Keep { reason },
            Self::Auto => StorageClass::Auto {
                since: auto_since.unwrap_or(now),
            },
        }
    }
}

/// True when `name` is a rebuildable cache directory.
#[must_use]
pub fn is_cache_dir_name(name: &str) -> bool {
    CACHE_DIR_NAMES.contains(&name)
}

/// Worktree class: attached, then dirty, then unmerged, otherwise Auto.
#[must_use]
pub fn classify_worktree(agent_attached: bool, dirty: bool, unmerged: bool) -> ClassHint {
    if agent_attached {
        return ClassHint::Keep(KeepReason::AgentAttached);
    }
    if dirty {
        return ClassHint::Keep(KeepReason::Uncommitted);
    }
    if unmerged {
        return ClassHint::Keep(KeepReason::Unmerged);
    }
    ClassHint::Auto
}

/// Cache is kept while the worktree's agent is running; otherwise rebuildable.
#[must_use]
pub fn classify_cache(agent_running: bool) -> ClassHint {
    classify_temp(agent_running)
}

/// Anything else under the zone is owned by KAS.
#[must_use]
pub const fn classify_other() -> ClassHint {
    ClassHint::Free
}

/// Temp is kept while the agent process is running.
#[must_use]
pub fn classify_temp(agent_running: bool) -> ClassHint {
    if agent_running {
        ClassHint::Keep(KeepReason::InUse)
    } else {
        ClassHint::Free
    }
}

/// Artifact is Free after 7 days or when its agent is gone; otherwise Keep (`recent`).
#[must_use]
pub fn classify_artifact(
    modified_at: OffsetDateTime,
    now: OffsetDateTime,
    agent_gone: bool,
) -> ClassHint {
    if agent_gone || now - modified_at >= ARTIFACT_FREE_AFTER {
        ClassHint::Free
    } else {
        ClassHint::Keep(KeepReason::Recent)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;
    use crate::storage::{KeepReason, StorageClass};
    use time::OffsetDateTime;

    #[test]
    fn worktree_class_table() {
        assert_eq!(
            classify_worktree(true, true, true),
            ClassHint::Keep(KeepReason::AgentAttached)
        );
        assert_eq!(
            classify_worktree(false, true, false),
            ClassHint::Keep(KeepReason::Uncommitted)
        );
        assert_eq!(
            classify_worktree(false, false, true),
            ClassHint::Keep(KeepReason::Unmerged)
        );
        assert_eq!(classify_worktree(false, false, false), ClassHint::Auto);
    }

    #[test]
    fn auto_since_is_kept_when_already_stored() {
        let stored = OffsetDateTime::UNIX_EPOCH;
        let now = stored + Duration::hours(3);
        assert_eq!(
            ClassHint::Auto.into_class(Some(stored), now),
            StorageClass::Auto { since: stored }
        );
        assert_eq!(
            ClassHint::Auto.into_class(None, now),
            StorageClass::Auto { since: now }
        );
    }

    #[test]
    fn temp_and_artifact_rules() {
        assert_eq!(classify_temp(true), ClassHint::Keep(KeepReason::InUse));
        assert_eq!(classify_temp(false), ClassHint::Free);
        let now = OffsetDateTime::UNIX_EPOCH + Duration::days(10);
        let recent = now - Duration::days(2);
        let old = now - Duration::days(8);
        assert_eq!(
            classify_artifact(recent, now, false),
            ClassHint::Keep(KeepReason::Recent)
        );
        assert_eq!(classify_artifact(old, now, false), ClassHint::Free);
        assert_eq!(classify_artifact(recent, now, true), ClassHint::Free);
        assert_eq!(classify_cache(true), ClassHint::Keep(KeepReason::InUse));
        assert_eq!(classify_cache(false), ClassHint::Free);
        assert_eq!(classify_other(), ClassHint::Free);
    }
}
