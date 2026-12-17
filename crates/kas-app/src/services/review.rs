//! Task review: branch snapshot, approve-and-merge, send back with comment.

use crate::{AppError, AppResult, BranchReview, Deps, MailboxService, MergeOutcome};
use kas_domain::{
    Agent, AgentId, AgentKind, AgentWorkspace, MessageKind, Project, ProjectId, Recipient, RepoId,
    Sender, Task, TaskCommand, TaskId, TaskStatus,
};
use std::path::PathBuf;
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
}

impl ReviewService {
    /// Builds a service over shared deps and the process-wide mailbox.
    #[must_use]
    pub fn new(deps: Deps, mailbox: Arc<MailboxService>) -> Arc<Self> {
        Arc::new(Self { deps, mailbox })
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
                let paths = self.worktree_paths(&task).await?;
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
        let Some(agent_id) = task.assignee() else {
            return Ok(ReviewTarget::NoAssignee);
        };
        let agent = self.load_agent(agent_id).await?;
        match agent.workspace() {
            None | Some(AgentWorkspace::InPlace { .. }) => Ok(ReviewTarget::InPlace),
            Some(AgentWorkspace::Worktree { cwd, repo }) => {
                let (repo_entity, review) = self.branch_for(task.project_id(), cwd, *repo).await?;
                Ok(ReviewTarget::Worktree {
                    repo: *repo,
                    repo_name: repo_entity.name,
                    review,
                })
            }
        }
    }

    async fn worktree_paths(&self, task: &Task) -> AppResult<WorktreePaths> {
        let agent_id = task
            .assignee()
            .ok_or_else(|| AppError::Validation("task has no assignee for merge".into()))?;
        let agent = self.load_agent(agent_id).await?;
        let Some(AgentWorkspace::Worktree { cwd, repo }) = agent.workspace().cloned() else {
            return Err(AppError::Validation(
                "assignee has no worktree to merge".into(),
            ));
        };
        let meta = self.repo_meta(task.project_id(), repo).await?;
        Ok(WorktreePaths {
            repo: meta.path,
            worktree: cwd,
        })
    }

    async fn branch_for(
        &self,
        project_id: ProjectId,
        cwd: &std::path::Path,
        repo: RepoId,
    ) -> AppResult<(RepoMeta, BranchReview)> {
        let meta = self.repo_meta(project_id, repo).await?;
        let review = self
            .deps
            .workspace
            .branch_review(&meta.path, cwd, &meta.default_branch)
            .await?;
        Ok((meta, review))
    }

    async fn repo_meta(&self, project_id: ProjectId, repo: RepoId) -> AppResult<RepoMeta> {
        let project = self.load_project(project_id).await?;
        let repo_entity = project
            .repos()
            .iter()
            .find(|item| item.id() == repo)
            .ok_or_else(|| AppError::NotFound {
                entity: "repo",
                id: repo.to_string(),
            })?;
        Ok(RepoMeta {
            name: repo_entity.name().as_str().to_owned(),
            path: repo_entity.path().to_path_buf(),
            default_branch: repo_entity.default_branch().to_owned(),
        })
    }

    async fn transition(&self, id: TaskId, command: TaskCommand) -> AppResult<Task> {
        super::task::TaskService::new(self.deps.clone())
            .apply(id, command)
            .await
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
        not_found("task", id.to_string(), self.deps.tasks.get(id).await?)
    }

    async fn load_agent(&self, id: AgentId) -> AppResult<Agent> {
        not_found("agent", id.to_string(), self.deps.agents.get(id).await?)
    }

    async fn load_project(&self, id: ProjectId) -> AppResult<Project> {
        not_found("project", id.to_string(), self.deps.projects.get(id).await?)
    }
}

struct RepoMeta {
    name: String,
    path: PathBuf,
    default_branch: String,
}

fn not_found<T>(entity: &'static str, id: String, value: Option<T>) -> AppResult<T> {
    value.ok_or(AppError::NotFound { entity, id })
}

struct WorktreePaths {
    repo: PathBuf,
    worktree: PathBuf,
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
