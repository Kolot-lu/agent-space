//! Fake hand-in commits: `handed-N`, merged once approve or the queue takes them.

use super::FakeWorkspace;
use crate::ports::{HandInHead, HeldRule, HeldWork, MissingCommit};
use crate::testing::util::lock;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Default)]
pub(super) struct HandInScript {
    made: Mutex<usize>,
    merged: Mutex<HashSet<String>>,
    stacked: Mutex<BTreeSet<(String, String)>>,
    missing: Mutex<HashSet<String>>,
    moved: Mutex<BTreeMap<String, String>>,
    twins: Mutex<BTreeMap<String, String>>,
    used: Mutex<Vec<String>>,
    held: Mutex<BTreeMap<String, HeldRule>>,
    asked_bases: Mutex<BTreeMap<String, Option<String>>>,
    absent: Mutex<BTreeMap<String, Vec<MissingCommit>>>,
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

    pub(super) fn head_past(&self, commit: &str) -> Option<String> {
        lock(&self.moved).get(commit).cloned()
    }

    pub(super) fn lookalikes(&self, commit: &str) -> Vec<(String, String)> {
        let twin = lock(&self.twins).get(commit).cloned();
        twin.map(|twin| (commit.to_owned(), twin))
            .into_iter()
            .collect()
    }

    pub(super) fn held(&self, base: Option<&str>, commit: &str) -> Option<HeldWork> {
        lock(&self.asked_bases).insert(commit.to_owned(), base.map(str::to_owned));
        lock(&self.held).get(commit).map(|rule| HeldWork {
            rule: *rule,
            commits: vec![commit.to_owned()],
        })
    }

    pub(super) fn absent(&self, commit: &str) -> Option<Vec<MissingCommit>> {
        lock(&self.absent).get(commit).cloned()
    }

    pub(super) fn used(&self, commit: &str) {
        lock(&self.used).push(commit.to_owned());
    }

    pub(super) fn merged(&self, commit: &str) {
        lock(&self.merged).insert(commit.to_owned());
    }

    pub(super) fn is_stacked(&self, below: &str, commit: &str) -> bool {
        lock(&self.stacked).contains(&(below.to_owned(), commit.to_owned()))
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

    /// Puts unreviewed work up to `head` on the branch `commit` was handed in from.
    pub fn move_branch(&self, commit: &str, head: &str) {
        lock(&self.hand_ins.moved).insert(commit.to_owned(), head.to_owned());
    }

    /// Gives the target a commit `twin` that looks like `commit` but changes something else.
    pub fn add_lookalike(&self, commit: &str, twin: &str) {
        lock(&self.hand_ins.twins).insert(commit.to_owned(), twin.to_owned());
    }

    /// Makes the hand-in `commit` sit on top of the commit `below`.
    pub fn stack_on(&self, below: &str, commit: &str) {
        lock(&self.hand_ins.stacked).insert((below.to_owned(), commit.to_owned()));
    }

    /// Puts the own work of the hand-in `commit` into the target, found by `rule`.
    pub fn hold_in_target(&self, commit: &str, rule: HeldRule) {
        lock(&self.hand_ins.held).insert(commit.to_owned(), rule);
    }

    /// The base the last question about the work of `commit` named.
    #[must_use]
    pub fn asked_base(&self, commit: &str) -> Option<Option<String>> {
        lock(&self.hand_ins.asked_bases).get(commit).cloned()
    }

    /// Commits of the branch of `commit` that the target has no patch of.
    pub fn set_missing_commits(&self, commit: &str, missing: &[(&str, &str)]) {
        let missing = missing
            .iter()
            .map(|(commit, subject)| MissingCommit {
                commit: (*commit).to_owned(),
                subject: (*subject).to_owned(),
            })
            .collect();
        lock(&self.hand_ins.absent).insert(commit.to_owned(), missing);
    }

    /// Makes a recorded commit disappear from the repository.
    pub fn lose_commit(&self, commit: &str) {
        lock(&self.hand_ins.missing).insert(commit.to_owned());
    }
}
