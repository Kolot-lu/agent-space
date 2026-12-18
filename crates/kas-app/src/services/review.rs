//! Task review: branch snapshot, approve-and-merge, send back with comment.

use super::agent_worktree::{WorktreeResolution, resolve_agent_worktree};
use super::checkpoint::{CheckpointService, LABEL_SENT_BACK, maybe_auto_checkpoint};
use crate::{AppError, AppEvent, AppResult, BranchReview, Deps, MailboxService, MergeOutcome};
use kas_domain::{
    AgentId, AgentKind, MessageKind, ProjectId, Recipient, RepoId, Sender, Task, TaskCommand,
    TaskId, TaskStatus,
};
use std::sync::Arc;

const SEND_BACK_COMMENT_MAX: usize = 4000;

/// Where a review task's changes live.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewTarget {
    /// Task has no assignee.
    NoAssignee,
    /// Assignee works in the project folder (nothing to merge).
    InPlace,
    /// Assignee has a worktree of one project repo.
    Worktree {
        /// Repository id.
        repo: RepoId,
        /// Repository display name.
        repo_name: String,
        /// Branch review snapshot.
        review: BranchReview,
    },
}

/// Task plus review target details.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskReview {
    /// Task under review.
    pub task: Task,
    /// Assignee when present.
    pub agent: Option<AgentId>,
    /// Merge target classification.
    pub target: ReviewTarget,
}

/// Outcome of [`ReviewService::approve`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApproveOutcome {
    /// Task marked done; optional merge commit id.
    Done {
        /// Full merge commit id when a worktree was merged.
        merge: Option<String>,
    },
    /// Merge refused due to conflicts; task stays in Review.
    Conflicts {
        /// Conflicted paths.
        files: Vec<String>,
    },
    /// User's checkout of the target is dirty; task stays in Review.
    TargetDirty {
        /// Dirty paths in the user repository.
        files: Vec<String>,
    },
}

/// Approves (and merges) or sends back tasks in Review.
pub struct ReviewService {
    deps: Deps,
    mailbox: Arc<MailboxService>,
    checkpoints: Option<Arc<CheckpointService>>,
}

impl ReviewService {
    /// Builds a service over shared deps and the process-wide mailbox.
    #[must_use]
    pub fn new(deps: Deps, mailbox: Arc<MailboxService>) -> Arc<Self> {
        Arc::new(Self {
            deps,
            mailbox,
            checkpoints: None,
        })
    }

    /// Attaches the shared checkpoint service (prune after approve).
    #[must_use]
    pub fn with_checkpoints(self: Arc<Self>, checkpoints: Arc<CheckpointService>) -> Arc<Self> {
        Arc::new(Self {
            deps: self.deps.clone(),
            mailbox: Arc::clone(&self.mailbox),
            checkpoints: Some(checkpoints),
        })
    }

    /// Loads the task and a branch review when the assignee has a worktree.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the task is missing, or runtime/storage failures.
    pub async fn get(&self, task: TaskId) -> AppResult<TaskReview> {
        let task = self.load_task(task).await?;
        let agent = task.assignee();
        let target = self.resolve_target(&task).await?;
        Ok(TaskReview {
            task,
            agent,
            target,
        })
    }

    /// Merges when needed and transitions Review → Done, or returns a refusal outcome.
    ///
    /// # Errors
    /// Returns [`AppError::Validation`] when the task is not in Review, or storage/runtime failures.
    pub async fn approve(&self, task_id: TaskId) -> AppResult<ApproveOutcome> {
        let task = self.load_task(task_id).await?;
        if *task.status() != TaskStatus::Review {
            return Err(AppError::Validation(
                "task must be in review to approve".into(),
            ));
        }
        let target = self.resolve_target(&task).await?;
        let merge_commit = match target {
            ReviewTarget::NoAssignee | ReviewTarget::InPlace => None,
            ReviewTarget::Worktree { review, .. } => {
                let message = merge_message(task.title().as_str(), &review.branch);
                let resolution = resolve_agent_worktree(&self.deps, &task).await?;
                let WorktreeResolution::Worktree(paths) = resolution else {
                    return Err(AppError::Validation(
                        "assignee has no worktree to merge".into(),
                    ));
                };
                match self
                    .deps
                    .workspace
                    .merge_branch(&paths.repo, &paths.worktree, &review.target, &message)
                    .await?
                {
                    MergeOutcome::Merged { commit } => Some((review.target, commit)),
                    MergeOutcome::NothingToMerge => None,
                    MergeOutcome::Conflicts { files } => {
                        return Ok(ApproveOutcome::Conflicts { files });
                    }
                    MergeOutcome::TargetDirty { files } => {
                        return Ok(ApproveOutcome::TargetDirty { files });
                    }
                }
            }
        };
        let done = self.transition(task_id, TaskCommand::Approve).await?;
        let (merge, note) = match merge_commit {
            Some((target, commit)) => {
                let note = approve_note(done.title().as_str(), Some(&target), Some(&commit));
                (Some(commit), note)
            }
            None => (None, approve_note(done.title().as_str(), None, None)),
        };
        self.notify_coordinator(task.project_id(), note).await;
        if let Some(checkpoints) = &self.checkpoints
            && let Err(err) = checkpoints.prune().await
        {
            tracing::warn!(%err, "checkpoint prune after approve failed");
        }
        Ok(ApproveOutcome::Done { merge })
    }

    /// Validates the comment, transitions Review → `InProgress`, and notifies assignee + coordinator.
    ///
    /// # Errors
    /// Returns [`AppError::Validation`] on bad comment or wrong status, or storage failures.
    pub async fn send_back(&self, task_id: TaskId, comment: String) -> AppResult<Task> {
        let comment = comment.trim().to_owned();
        if comment.is_empty() || comment.chars().count() > SEND_BACK_COMMENT_MAX {
            return Err(AppError::Validation(format!(
                "comment must be 1..={SEND_BACK_COMMENT_MAX} characters"
            )));
        }
        let before = self.load_task(task_id).await?;
        if *before.status() != TaskStatus::Review {
            return Err(AppError::Validation(
                "task must be in review to request changes".into(),
            ));
        }
        let title = before.title().as_str().to_owned();
        let project = before.project_id();
        let assignee = before.assignee();
        let agent_label = match assignee {
            Some(id) => self
                .deps
                .agents
                .get(id)
                .await?
                .map(|agent| agent.name().as_str().to_owned()),
            None => None,
        };
        let task = self
            .transition(task_id, TaskCommand::RequestChanges)
            .await?;
        maybe_auto_checkpoint(&self.deps, &task, LABEL_SENT_BACK).await;
        if let Some(agent_id) = assignee {
            let body = format!("Changes requested on \"{title}\": {comment}");
            if let Err(err) = self
                .mailbox
                .send(
                    project,
                    Sender::User,
                    Recipient::Agent { id: agent_id },
                    MessageKind::Note,
                    "changes requested".into(),
                    body,
                    None,
                )
                .await
            {
                tracing::warn!(%err, "review send-back assignee note failed");
            }
        }
        if let Some(name) = agent_label {
            let body = format!("{title} sent back to {name}.");
            self.notify_coordinator(project, body).await;
        }
        Ok(task)
    }

    async fn resolve_target(&self, task: &Task) -> AppResult<ReviewTarget> {
        match resolve_agent_worktree(&self.deps, task).await? {
            WorktreeResolution::NoAssignee => Ok(ReviewTarget::NoAssignee),
            WorktreeResolution::InPlace { .. } => Ok(ReviewTarget::InPlace),
            WorktreeResolution::Worktree(paths) => {
                let review = self
                    .deps
                    .workspace
                    .branch_review(&paths.repo, &paths.worktree, &paths.default_branch)
                    .await?;
                Ok(ReviewTarget::Worktree {
                    repo: paths.repo_id,
                    repo_name: paths.repo_name,
                    review,
                })
            }
        }
    }

    /// Applies a command and persists without `TaskService` auto-checkpoints.
    async fn transition(&self, id: TaskId, command: TaskCommand) -> AppResult<Task> {
        let mut task = self.load_task(id).await?;
        task.apply(command)?;
        self.deps.tasks.save(&task).await?;
        self.deps
            .bus
            .publish(AppEvent::TaskSaved { task: task.clone() });
        Ok(task)
    }

    async fn notify_coordinator(&self, project: ProjectId, body: String) {
        let coordinators = match self.deps.agents.list_by_project(project).await {
            Ok(agents) => agents,
            Err(err) => {
                tracing::warn!(%err, "review coordinator lookup failed");
                return;
            }
        };
        let Some(coordinator) = coordinators
            .into_iter()
            .find(|agent| agent.kind() == AgentKind::Coordinator)
        else {
            return;
        };
        let subject: String = body.chars().take(80).collect();
        if let Err(err) = self
            .mailbox
            .send(
                project,
                Sender::System,
                Recipient::Agent {
                    id: coordinator.id(),
                },
                MessageKind::Note,
                subject,
                body,
                None,
            )
            .await
        {
            tracing::warn!(%err, "review coordinator note failed");
        }
    }

    async fn load_task(&self, id: TaskId) -> AppResult<Task> {
        super::lookup::not_found("task", id.to_string(), self.deps.tasks.get(id).await?)
    }
}

fn merge_message(title: &str, branch: &str) -> String {
    format!("{title}\n\nMerged from {branch}.")
}

fn approve_note(title: &str, target: Option<&str>, commit: Option<&str>) -> String {
    match (target, commit) {
        (Some(target), Some(commit)) => {
            let short = short_sha(commit);
            format!("{title}: approved and merged into {target} ({short}).")
        }
        _ => format!("{title}: approved."),
    }
}

fn short_sha(commit: &str) -> &str {
    let end = commit
        .char_indices()
        .nth(7)
        .map_or(commit.len(), |(i, _)| i);
    &commit[..end]
}
