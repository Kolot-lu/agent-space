//! Removing one build output directory: move it aside, delete it in the background.

use super::StorageService;
use super::budget_candidates::Candidate;
use super::classify::sum_classes;
use super::resolve_zone;
use super::screen::LastAutoCleanup;
use crate::AppEvent;
use crate::services::lock;
use kas_domain::AgentId;
use std::path::{Path, PathBuf};
use std::sync::Weak;
use std::sync::atomic::Ordering;

/// Where build output waits for deletion, under the zone or the data directory.
const TRASH: &str = "build-trash";

impl StorageService {
    /// Deletes what an earlier run of the daemon moved aside and did not finish deleting.
    pub async fn empty_build_trash(&self) {
        let _pass = self.build.pass.lock().await;
        let Ok(projects) = self.deps.projects.list().await else {
            return;
        };
        let roots = projects
            .iter()
            .map(resolve_zone)
            .chain(std::iter::once(self.deps.data_dir.clone()));
        for root in roots {
            let Ok(entries) = std::fs::read_dir(root.join(TRASH)) else {
                continue;
            };
            for entry in entries.flatten() {
                if let Err(err) = self.deps.scanner.remove_under(&root, &entry.path()).await {
                    tracing::warn!(path = %entry.path().display(), %err, "could not empty trash");
                }
            }
        }
    }

    fn queue_note(&self, candidate: &Candidate, users: Vec<AgentId>) {
        let mut notes = lock(&self.build.notes);
        for user in users {
            notes
                .entry(user)
                .or_default()
                .push(candidate.dir.display().to_string());
        }
    }

    /// Renames the directory out of the worktree and deletes it in the background, so a
    /// command never waits for the deletion.
    pub(super) async fn free_candidate(
        &self,
        candidate: &Candidate,
        volume: Option<PathBuf>,
    ) -> bool {
        if !self
            .deps
            .scanner
            .is_build_output(&candidate.worktree, &candidate.dir)
            .await
        {
            return false;
        }
        let id = self.build.next_deletion.fetch_add(1, Ordering::Relaxed);
        let aside = candidate
            .trash_root
            .join(TRASH)
            .join(format!("{}-{id}", self.now().unix_timestamp_nanos()));
        if let Some(parent) = aside.parent()
            && self.deps.scanner.ensure_dir(parent).await.is_err()
        {
            return false;
        }
        // Checked again here: the worktree may have become busy since it was chosen.
        let Some((_, users)) = self.worktree_users(candidate).await else {
            return false;
        };
        if !self.move_aside(candidate, &aside) {
            return false;
        }
        self.queue_note(candidate, users);
        if let Some(volume) = volume {
            lock(&self.build.deleting).insert(id, (volume, candidate.bytes));
        }
        self.delete_in_background(id, candidate.trash_root.clone(), aside);
        self.record_freed(candidate);
        true
    }

    fn move_aside(&self, candidate: &Candidate, aside: &Path) -> bool {
        let mut moved = false;
        let mut act = || match self.deps.scanner.move_aside(&candidate.dir, aside) {
            Ok(()) => moved = true,
            Err(err) => tracing::warn!(dir = %candidate.dir.display(), %err, "could not free"),
        };
        let commands = lock(&self.build.worktree_use)
            .as_ref()
            .and_then(Weak::upgrade);
        match commands {
            Some(commands) => {
                commands.while_no_command(&candidate.worktree, &mut act);
            }
            None => act(),
        }
        moved
    }

    fn delete_in_background(&self, id: u64, root: PathBuf, aside: PathBuf) {
        let Some(this) = self.upgrade() else {
            return;
        };
        tokio::spawn(async move {
            if let Err(err) = this.deps.scanner.remove_under(&root, &aside).await {
                tracing::warn!(path = %aside.display(), %err, "could not delete build output");
            }
            lock(&this.build.deleting).remove(&id);
        });
    }

    fn record_freed(&self, candidate: &Candidate) {
        tracing::info!(
            project = %candidate.project,
            dir = %candidate.dir.display(),
            bytes = candidate.bytes,
            "freed build output"
        );
        let now = self.now();
        let mut last = lock(&self.build.last_freed);
        let entry = last.entry(candidate.project).or_insert(LastAutoCleanup {
            at: now,
            freed_bytes: 0,
        });
        // One pass frees several directories; they count together.
        if entry.at != now {
            *entry = LastAutoCleanup {
                at: now,
                freed_bytes: 0,
            };
        }
        entry.freed_bytes = entry.freed_bytes.saturating_add(candidate.bytes);
        drop(last);
        self.forget_item(candidate);
        self.deps.bus.publish(AppEvent::StorageChanged {
            project: candidate.project,
        });
    }

    /// Drops the freed directory from the cached report, so the next pass does not count it.
    fn forget_item(&self, candidate: &Candidate) {
        let mut reports = lock(&self.reports);
        let Some(report) = reports.get_mut(&candidate.project) else {
            return;
        };
        for item in &mut report.items {
            let before = item.children.len();
            item.children
                .retain(|child| child.rel_path != candidate.rel_path);
            if item.children.len() < before {
                item.bytes = item.bytes.saturating_sub(candidate.bytes);
            }
        }
        (
            report.total_bytes,
            report.free_bytes,
            report.auto_bytes,
            report.keep_bytes,
        ) = sum_classes(&report.items);
    }
}
