//! [`CheckpointService`] use cases.

use super::super::agent_worktree::{WorktreeResolution, resolve_agent_worktree};
use crate::{
    AgentService, AppError, AppResult, Checkpoint, CheckpointList, Deps, FileChange, MailboxService,
};
use kas_domain::{AgentId, AgentStatus, MessageKind, Recipient, Sender, Task, TaskId, TaskStatus};
use std::sync::Arc;
use time::Duration;

const LABEL_MAX: usize = 200;
const NEED_WORKTREE: &str = "checkpoints need an agent working in its own worktree";
const DONE_MESSAGE: &str = "the task is merged; roll back is no longer available";
const PRUNE_AFTER_DAYS: i64 = 14;

/// Where checkpoints live for a task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckpointTarget {
    /// Task has no assignee.
    NoAssignee,
    /// Assignee works in the project folder.
    InPlace,
    /// Assignee has a worktree; list of snapshots.
    Worktree {
        /// Snapshots newest first.
        list: CheckpointList,
    },
}

/// Task plus checkpoint target details.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskCheckpoints {
    /// Task id.
    pub task: TaskId,
    /// Assignee when present.
    pub agent: Option<AgentId>,
    /// Checkpoint availability.
    pub target: CheckpointTarget,
}

/// Outcome of [`CheckpointService::rollback`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackOutcome {
    /// Backup checkpoint taken before restore.
    pub backup: Checkpoint,
    /// Whether the assignee was paused for the rollback.
    pub paused_agent: bool,
}

/// Lists, creates, diffs and rolls back task worktree checkpoints.
pub struct CheckpointService {
    deps: Deps,
    agents: Arc<AgentService>,
    mailbox: Arc<MailboxService>,
}

impl CheckpointService {
    /// Builds a service over shared deps, agent pause and mailbox.
    #[must_use]
    pub fn new(deps: Deps, agents: Arc<AgentService>, mailbox: Arc<MailboxService>) -> Arc<Self> {
        Arc::new(Self {
            deps,
            agents,
            mailbox,
        })
    }

    /// Loads checkpoints for a task (or explains why there are none).
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the task is missing, or storage/runtime failures.
    pub async fn list(&self, task_id: TaskId) -> AppResult<TaskCheckpoints> {
        let task = self.load_task(task_id).await?;
        let agent = task.assignee();
        let target = match resolve_agent_worktree(&self.deps, &task).await? {
            WorktreeResolution::NoAssignee => CheckpointTarget::NoAssignee,
            WorktreeResolution::InPlace { .. } => CheckpointTarget::InPlace,
            WorktreeResolution::Worktree(paths) => {
                let list = self
                    .deps
                    .workspace
                    .list_checkpoints(&paths.worktree, &task_id.to_string())
                    .await?;
                CheckpointTarget::Worktree { list }
            }
        };
        Ok(TaskCheckpoints {
            task: task_id,
            agent,
            target,
        })
    }

    /// Creates a manual checkpoint (label 1..=200 characters after trim).
    ///
    /// # Errors
    /// Returns validation when there is no worktree or the label is bad, or runtime failures.
    pub async fn create(&self, task_id: TaskId, label: String) -> AppResult<Checkpoint> {
        let label = validate_label(&label)?;
        let task = self.load_task(task_id).await?;
        let paths = require_worktree(&self.deps, &task).await?;
        self.deps
            .workspace
            .create_checkpoint(&paths.worktree, &task_id.to_string(), &label)
            .await
    }

    /// Diff of a checkpoint against the current worktree state.
    ///
    /// # Errors
    /// Returns validation / not found / runtime failures.
    pub async fn diff(&self, task_id: TaskId, number: u32) -> AppResult<Vec<FileChange>> {
        let task = self.load_task(task_id).await?;
        let paths = require_worktree(&self.deps, &task).await?;
        self.deps
            .workspace
            .checkpoint_diff(&paths.worktree, &task_id.to_string(), number)
            .await
    }

    /// Rolls back to a checkpoint after pausing (when needed) and taking a backup.
    ///
    /// # Errors
    /// Returns validation for Done / no worktree, not found for missing numbers, or failures.
    pub async fn rollback(&self, task_id: TaskId, number: u32) -> AppResult<RollbackOutcome> {
        let task = self.load_task(task_id).await?;
        if *task.status() == TaskStatus::Done {
            return Err(AppError::Validation(DONE_MESSAGE.into()));
        }
        let paths = require_worktree(&self.deps, &task).await?;
        let list = self
            .deps
            .workspace
            .list_checkpoints(&paths.worktree, &task_id.to_string())
            .await?;
        let target = list
            .items
            .iter()
            .find(|item| item.number == number)
            .ok_or_else(|| AppError::NotFound {
                entity: "checkpoint",
                id: format!("{task_id}/{number}"),
            })?;
        let target_label = target.label.clone();
        let paused_agent = self.pause_if_needed(paths.agent_id).await?;
        let backup_label = format!("Backup before rolling back to “{target_label}”");
        let backup = self
            .deps
            .workspace
            .create_checkpoint(&paths.worktree, &task_id.to_string(), &backup_label)
            .await?;
        self.deps
            .workspace
            .restore_checkpoint(&paths.worktree, &task_id.to_string(), number)
            .await?;
        self.notify_rollback(&task, &target_label, &backup.label)
            .await;
        Ok(RollbackOutcome {
            backup,
            paused_agent,
        })
    }

    /// Deletes checkpoints for missing tasks and old Done tasks; returns total deleted.
    ///
    /// Best-effort per repo and per task: a failure is logged and skipped so other repos
    /// keep pruning. Returns storage failures only when listing projects fails.
    ///
    /// # Errors
    /// Returns storage failures from listing projects.
    pub async fn prune(&self) -> AppResult<u32> {
        let projects = self.deps.projects.list().await?;
        let now = self.deps.clock.now();
        let mut deleted = 0_u32;
        for project in projects {
            for repo in project.repos() {
                let tasks = match self.deps.workspace.checkpoint_tasks(repo.path()).await {
                    Ok(tasks) => tasks,
                    Err(err) => {
                        tracing::warn!(
                            %err,
                            repo = %repo.path().display(),
                            "checkpoint prune: listing tasks failed"
                        );
                        continue;
                    }
                };
                for (task_key, newest_at) in tasks {
                    let should_delete = match parse_task_id(&task_key) {
                        None => true,
                        Some(id) => match self.deps.tasks.get(id).await {
                            Ok(None) => true,
                            Ok(Some(task)) if *task.status() == TaskStatus::Done => {
                                let age = now
                                    - time::OffsetDateTime::from_unix_timestamp(newest_at)
                                        .unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
                                age >= Duration::days(PRUNE_AFTER_DAYS)
                            }
                            Ok(Some(_)) => false,
                            Err(err) => {
                                tracing::warn!(
                                    %err,
                                    task = %task_key,
                                    "checkpoint prune: task lookup failed"
                                );
                                continue;
                            }
                        },
                    };
                    if !should_delete {
                        continue;
                    }
                    match self
                        .deps
                        .workspace
                        .delete_checkpoints(repo.path(), &task_key, 0)
                        .await
                    {
                        Ok(count) => deleted = deleted.saturating_add(count),
                        Err(err) => {
                            tracing::warn!(
                                %err,
                                task = %task_key,
                                repo = %repo.path().display(),
                                "checkpoint prune: delete failed"
                            );
                        }
                    }
                }
            }
        }
        Ok(deleted)
    }

    async fn pause_if_needed(&self, agent_id: AgentId) -> AppResult<bool> {
        let agent = self.agents.get(agent_id).await?;
        match agent.status() {
            AgentStatus::Pausing => Ok(true),
            AgentStatus::Running
            | AgentStatus::WaitingPermission
            | AgentStatus::WaitingLimit { .. } => {
                self.agents.pause(agent_id).await?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    async fn notify_rollback(&self, task: &Task, label: &str, backup_label: &str) {
        let Some(agent_id) = task.assignee() else {
            return;
        };
        let title = task.title().as_str();
        let body = format!(
            "Your worktree for \"{title}\" was rolled back to checkpoint \"{label}\". Later work is saved as checkpoint \"{backup_label}\"."
        );
        match self
            .mailbox
            .send(
                task.project_id(),
                Sender::User,
                Recipient::Agent { id: agent_id },
                MessageKind::Note,
                "worktree rolled back".into(),
                body,
                None,
            )
            .await
        {
            Ok(_) => {}
            Err(err) => tracing::warn!(%err, "checkpoint rollback note failed"),
        }
    }

    async fn load_task(&self, id: TaskId) -> AppResult<Task> {
        super::super::lookup::not_found("task", id.to_string(), self.deps.tasks.get(id).await?)
    }
}

async fn require_worktree(
    deps: &Deps,
    task: &Task,
) -> AppResult<super::super::agent_worktree::ResolvedWorktree> {
    match resolve_agent_worktree(deps, task).await? {
        WorktreeResolution::Worktree(paths) => Ok(paths),
        WorktreeResolution::NoAssignee | WorktreeResolution::InPlace { .. } => {
            Err(AppError::Validation(NEED_WORKTREE.into()))
        }
    }
}

fn validate_label(label: &str) -> AppResult<String> {
    let label = label.trim().to_owned();
    let count = label.chars().count();
    if count == 0 || count > LABEL_MAX {
        return Err(AppError::Validation(format!(
            "checkpoint label must be 1..={LABEL_MAX} characters"
        )));
    }
    Ok(label)
}

fn parse_task_id(raw: &str) -> Option<TaskId> {
    raw.parse().ok()
}
