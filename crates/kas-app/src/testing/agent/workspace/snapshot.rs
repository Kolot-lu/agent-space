//! Scripted read-only snapshots for [`super::FakeWorkspace`].

use super::FakeWorkspace;
use crate::testing::util::lock;
use std::path::PathBuf;
use std::sync::Mutex;

/// Calls and switches for [`crate::ports::Workspace::create_snapshot`].
#[derive(Default)]
pub(super) struct SnapshotScript {
    pub(super) calls: Mutex<Vec<(PathBuf, String)>>,
    pub(super) dirty: Mutex<bool>,
}

impl FakeWorkspace {
    /// Snapshots created so far: `(repo path, branch)`.
    #[must_use]
    pub fn snapshot_calls(&self) -> Vec<(PathBuf, String)> {
        lock(&self.snapshots.calls).clone()
    }

    /// Next [`crate::ports::Workspace::create_snapshot`] reports a dirty, untouched snapshot.
    pub fn keep_next_snapshot_dirty(&self) {
        *lock(&self.snapshots.dirty) = true;
    }
}
