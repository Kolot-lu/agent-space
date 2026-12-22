//! [`MergeQueueService`] public API.

use super::worker;
use crate::ports::MergeQueueRepo;
use crate::services::review::ReviewService;
use crate::{AppError, AppResult, CommandService, Deps, RepoReview};
use kas_domain::{MergeEntry, MergeEntryId, MergeStep, ProjectId, RepoId, Task, TaskId};
use std::collections::HashSet;
use std::sync::{Arc, Mutex, Weak};
use time::OffsetDateTime;

/// Position of a queued repo (`1` = next).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueuedRepo {
    /// Repository id.
    pub repo: RepoId,
    /// Repository display name.
    pub repo_name: String,
    /// 1-based place in that repo's queue.
    pub position: u32,
}

/// Background merge queue: one worker per `(project, repo)`.
pub struct MergeQueueService {
    pub(super) deps: Deps,
    pub(super) entries: Arc<dyn MergeQueueRepo>,
    pub(super) commands: Arc<CommandService>,
    pub(super) mailbox: Arc<crate::MailboxService>,
    pub(super) review: Mutex<Option<Arc<ReviewService>>>,
    running: Mutex<HashSet<(ProjectId, RepoId)>>,
    self_weak: Weak<Self>,
}

impl MergeQueueService {
    /// Builds the queue over store, commands and mailbox. Bind [`ReviewService`] after.
    #[must_use]
    pub fn new(
        deps: Deps,
        entries: Arc<dyn MergeQueueRepo>,
        commands: Arc<CommandService>,
        mailbox: Arc<crate::MailboxService>,
    ) -> Arc<Self> {
        Arc::new_cyclic(|weak| Self {
            deps,
            entries,
            commands,
            mailbox,
            review: Mutex::new(None),
            running: Mutex::new(HashSet::new()),
            self_weak: weak.clone(),
        })
    }

    /// Binds review so workers can approve or send tasks back.
    pub fn bind_review(&self, review: Arc<ReviewService>) {
        *crate::services::lock(&self.review) = Some(review);
    }

    pub(super) fn review(&self) -> AppResult<Arc<ReviewService>> {
        crate::services::lock(&self.review)
            .clone()
            .ok_or_else(|| AppError::Runtime("merge queue review is not bound".into()))
    }

    /// True when any of `repos` has at least one merge check.
    pub async fn applies(&self, task: &Task, repos: &[RepoReview]) -> AppResult<bool> {
        let project = crate::services::lookup::load_project(&self.deps, task.project_id()).await?;
        Ok(repos.iter().any(|review| {
            project
                .repos()
                .iter()
                .find(|repo| repo.id() == review.repo)
                .is_some_and(|repo| !repo.merge_checks().is_empty())
        }))
    }

    /// True when the task already has an active or blocked queue entry.
    pub async fn task_queued(&self, task: &Task) -> AppResult<bool> {
        let entries = self.entries.list_project(task.project_id()).await?;
        Ok(entries
            .iter()
            .any(|entry| entry.task() == task.id() && !entry.step().is_final()))
    }

    /// Inserts one queued entry per checkout and starts the repo workers.
    ///
    /// # Errors
    /// Validation when the task is already queued, or storage failures.
    pub async fn enqueue(&self, task: &Task, repos: &[RepoReview]) -> AppResult<Vec<QueuedRepo>> {
        if self.task_queued(task).await? {
            return Err(AppError::Validation("already queued for merge".into()));
        }
        let now = self.deps.clock.now();
        let mut queued = Vec::with_capacity(repos.len());
        for review in repos {
            let entry = MergeEntry::new(kas_domain::NewMergeEntry {
                id: MergeEntryId::from_uuid(self.deps.ids.next_uuid()),
                project: task.project_id(),
                task: task.id(),
                repo: review.repo,
                repo_name: review.repo_name.clone(),
                branch: review.review.branch.clone(),
                target: review.review.target.clone(),
                now,
            })?;
            self.entries.insert(&entry).await?;
            self.publish(&entry);
            let position = self.position_of(&entry).await?;
            queued.push(QueuedRepo {
                repo: review.repo,
                repo_name: review.repo_name.clone(),
                position,
            });
            self.ensure_worker(task.project_id(), review.repo);
        }
        Ok(queued)
    }

    /// Lists a project's merge-queue entries, oldest first.
    ///
    /// # Errors
    /// Storage failures.
    pub async fn list(&self, project: ProjectId) -> AppResult<Vec<MergeEntry>> {
        self.entries.list_project(project).await
    }

    pub(super) fn ensure_worker(&self, project: ProjectId, repo: RepoId) {
        {
            let mut running = crate::services::lock(&self.running);
            if !running.insert((project, repo)) {
                return;
            }
        }
        let Some(service) = self.self_weak.upgrade() else {
            crate::services::lock(&self.running).remove(&(project, repo));
            return;
        };
        tokio::spawn(async move {
            worker::run_repo(Arc::clone(&service), project, repo).await;
            crate::services::lock(&service.running).remove(&(project, repo));
            if service.has_queued(project, repo).await {
                service.ensure_worker(project, repo);
            }
        });
    }

    async fn has_queued(&self, project: ProjectId, repo: RepoId) -> bool {
        self.entries
            .list_project(project)
            .await
            .is_ok_and(|entries| {
                entries
                    .iter()
                    .any(|entry| entry.repo() == repo && matches!(entry.step(), MergeStep::Queued))
            })
    }

    async fn position_of(&self, entry: &MergeEntry) -> AppResult<u32> {
        let queued: Vec<MergeEntry> = self
            .entries
            .list_project(entry.project())
            .await?
            .into_iter()
            .filter(|item| item.repo() == entry.repo() && matches!(item.step(), MergeStep::Queued))
            .collect();
        let index = queued
            .iter()
            .position(|item| item.id() == entry.id())
            .unwrap_or(queued.len().saturating_sub(1));
        Ok(u32::try_from(index.saturating_add(1)).unwrap_or(u32::MAX))
    }

    pub(super) async fn kill_check(&self, entry: &MergeEntry) -> AppResult<()> {
        let Some(run) = check_run(entry) else {
            return Ok(());
        };
        self.stop_run(entry.project(), run).await
    }

    pub(super) async fn stop_run(
        &self,
        project: kas_domain::ProjectId,
        run: kas_domain::CommandId,
    ) -> AppResult<()> {
        let scope = crate::ProjectScope::Project(project);
        let snapshot = match self.commands.get(scope, run) {
            Ok(snapshot) => snapshot,
            Err(AppError::NotFound { .. }) => return Ok(()),
            Err(err) => return Err(err),
        };
        match snapshot.status() {
            kas_domain::CommandStatus::Queued { .. } => {
                let _ = self.commands.cancel(scope, run, kas_domain::Killer::User);
            }
            kas_domain::CommandStatus::Running { .. } => {
                let _ = self
                    .commands
                    .kill(
                        scope,
                        run,
                        kas_domain::Killer::User,
                        "merge cancelled".into(),
                    )
                    .await;
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) async fn oldest_queued(
        &self,
        project: ProjectId,
        repo: RepoId,
    ) -> AppResult<Option<MergeEntry>> {
        Ok(self
            .entries
            .list_project(project)
            .await?
            .into_iter()
            .find(|entry| entry.repo() == repo && matches!(entry.step(), MergeStep::Queued)))
    }

    pub(super) async fn load_task(&self, task: TaskId) -> AppResult<Task> {
        crate::services::lookup::not_found(
            "task",
            task.to_string(),
            self.deps.tasks.get(task).await?,
        )
    }

    pub(super) async fn reload(&self, id: MergeEntryId) -> AppResult<MergeEntry> {
        crate::services::lookup::not_found(
            "merge_entry",
            id.to_string(),
            self.entries.get(id).await?,
        )
    }

    pub(super) fn now(&self) -> OffsetDateTime {
        self.deps.clock.now()
    }
}

fn check_run(entry: &MergeEntry) -> Option<kas_domain::CommandId> {
    match entry.step() {
        MergeStep::Checking { run, .. } => *run,
        _ => None,
    }
}
