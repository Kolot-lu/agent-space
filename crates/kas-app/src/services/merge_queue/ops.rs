//! Cancel, retry, set-checks and startup resume.

use super::service::MergeQueueService;
use crate::{AppError, AppResult};
use kas_domain::{
    MergeCheck, MergeEntry, MergeEntryId, MergeStep, ProjectId, Repo, RepoId, TaskId,
};
use std::collections::HashSet;
use std::time::Duration;

const FINISHED_KEEP: Duration = Duration::from_hours(720);

impl MergeQueueService {
    /// Cancels active and blocked entries of `task`. The task stays in Review.
    ///
    /// # Errors
    /// Storage or kill failures.
    pub async fn cancel_task(&self, task: TaskId) -> AppResult<Vec<MergeEntry>> {
        let loaded = self.load_task(task).await?;
        let mut changed = Vec::new();
        for mut entry in self.entries.list_project(loaded.project_id()).await? {
            if entry.task() != task || entry.step().is_final() {
                continue;
            }
            let running = entry.clone();
            entry.advance_to(MergeStep::Cancelled, self.now())?;
            self.save_step(&entry).await?;
            self.kill_check(&running).await?;
            changed.push(entry);
        }
        Ok(changed)
    }

    /// Moves a blocked entry back to queued and starts its worker.
    ///
    /// # Errors
    /// `NotFound`, Validation when the entry is not blocked, or storage failures.
    pub async fn retry(&self, entry_id: MergeEntryId) -> AppResult<MergeEntry> {
        let mut entry = crate::services::lookup::not_found(
            "merge_entry",
            entry_id.to_string(),
            self.entries.get(entry_id).await?,
        )?;
        if !matches!(entry.step(), MergeStep::Blocked { .. }) {
            return Err(AppError::Validation(
                "only a blocked merge can be retried".into(),
            ));
        }
        entry.advance_to(MergeStep::Queued, self.now())?;
        self.save_step(&entry).await?;
        self.ensure_worker(entry.project(), entry.repo());
        Ok(entry)
    }

    /// Replaces a repository's merge checks.
    ///
    /// # Errors
    /// `NotFound` or domain validation of the check list.
    pub async fn set_checks(
        &self,
        project: ProjectId,
        repo: RepoId,
        checks: Vec<MergeCheck>,
    ) -> AppResult<Repo> {
        let mut loaded = crate::services::lookup::load_project(&self.deps, project).await?;
        let mut repos = loaded.repos().to_vec();
        let Some(target) = repos.iter_mut().find(|item| item.id() == repo) else {
            return Err(AppError::NotFound {
                entity: "repo",
                id: repo.to_string(),
            });
        };
        target.set_merge_checks(checks)?;
        let updated = target.clone();
        loaded.set_repos(repos)?;
        self.deps.projects.save(&loaded).await?;
        Ok(updated)
    }

    /// Daemon start: prune old finished rows, requeue running steps, start workers.
    ///
    /// # Errors
    /// Storage failures.
    pub async fn resume(&self) -> AppResult<()> {
        let secs = i64::try_from(FINISHED_KEEP.as_secs()).unwrap_or(i64::MAX);
        let cutoff = self.now().saturating_sub(time::Duration::seconds(secs));
        self.entries.delete_finished_before(cutoff).await?;
        let mut starts = HashSet::new();
        for mut entry in self.entries.list_active().await? {
            if entry.step().is_running_step() {
                entry.advance_to(MergeStep::Queued, self.now())?;
                self.save_step(&entry).await?;
            }
            if matches!(entry.step(), MergeStep::Queued) {
                starts.insert((entry.project(), entry.repo()));
            }
        }
        for (project, repo) in starts {
            self.ensure_worker(project, repo);
        }
        Ok(())
    }
}
