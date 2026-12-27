//! Fake hand-in commits: `handed-N`, merged once approve or the queue takes them.

use super::FakeWorkspace;
use crate::ports::HandInHead;
use crate::testing::util::lock;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Default)]
pub(super) struct HandInScript {
    made: Mutex<usize>,
    merged: Mutex<HashSet<String>>,
    missing: Mutex<HashSet<String>>,
    used: Mutex<Vec<String>>,
    kept: Mutex<BTreeMap<(PathBuf, String), String>>,
}

impl HandInScript {
    pub(super) fn record(&self) -> HandInHead {
        let mut made = lock(&self.made);
        *made += 1;
        HandInHead {
            branch: "kas/fake/agent".into(),
            commit: format!("handed-{made}"),
        }
    }

    pub(super) fn keep(&self, repo: &Path, task: &str, commit: &str) {
        lock(&self.kept).insert((repo.to_path_buf(), task.to_owned()), commit.to_owned());
    }

    pub(super) fn release(&self, repo: &Path, task: &str) {
        lock(&self.kept).remove(&(repo.to_path_buf(), task.to_owned()));
    }

    pub(super) fn exists(&self, commit: &str) -> bool {
        !lock(&self.missing).contains(commit)
    }

    pub(super) fn used(&self, commit: &str) {
        lock(&self.used).push(commit.to_owned());
    }

    pub(super) fn merged(&self, commit: &str) {
        lock(&self.merged).insert(commit.to_owned());
    }

    pub(super) fn is_merged(&self, commit: &str) -> bool {
        lock(&self.merged).contains(commit)
    }
}

impl FakeWorkspace {
    /// Recorded commits that were merged, built into a candidate or pushed, in call order.
    #[must_use]
    pub fn used_hand_ins(&self) -> Vec<String> {
        lock(&self.hand_ins.used).clone()
    }

    /// Commits currently held by a hand-in ref, ordered by repository and task.
    #[must_use]
    pub fn kept_commits(&self) -> Vec<String> {
        lock(&self.hand_ins.kept).values().cloned().collect()
    }

    /// Makes a recorded commit disappear from the repository.
    pub fn lose_commit(&self, commit: &str) {
        lock(&self.hand_ins.missing).insert(commit.to_owned());
    }
}
