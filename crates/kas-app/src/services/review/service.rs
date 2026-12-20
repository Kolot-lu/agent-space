//! [`ReviewService`] approve, send-back and target resolution.

use super::notes::{approve_note, format_send_back_body, merge_message};
use super::types::{ApproveOutcome, ReviewTarget, TaskReview};
use crate::services::agent_worktree::{WorktreeResolution, resolve_agent_worktree};
use crate::services::checkpoint::{CheckpointService, LABEL_SENT_BACK, maybe_auto_checkpoint};
use crate::{
    AppError, AppResult, AutonomyService, Deps, MailboxService, MergeOutcome, RulesService,
};
use kas_domain::{
    AgentKind, MessageKind, ProjectId, Recipient, Sender, Task, TaskCommand, TaskId, TaskStatus,
};
use std::sync::Arc;

const SEND_BACK_COMMENT_MAX: usize = 4000;

/// Approves (and merges) or sends back tasks in Review.
pub struct ReviewService {
    deps: Deps,
    mailbox: Arc<MailboxService>,
    checkpoints: Option<Arc<CheckpointService>>,
    rules: Option<Arc<RulesService>>,
    autonomy: Option<Arc<AutonomyService>>,
}

impl ReviewService {
    /// Builds a service over shared deps and the process-wide mailbox.
    #[must_use]
    pub fn new(deps: Deps, mailbox: Arc<MailboxService>) -> Arc<Self> {
        Arc::new(Self {
            deps,
            mailbox,
            checkpoints: None,
            rules: None,
            autonomy: None,
        })
    }

    /// Attaches the shared checkpoint service (prune after approve).
    #[must_use]
    pub fn with_checkpoints(self: Arc<Self>, checkpoints: Arc<CheckpointService>) -> Arc<Self> {
        self.rebuild(Some(checkpoints), self.rules.clone(), self.autonomy.clone())
    }

    /// Attaches the rules service so repeated review comments can become proposals.
    #[must_use]
    pub fn with_rules(self: Arc<Self>, rules: Arc<RulesService>) -> Arc<Self> {
        self.rebuild(self.checkpoints.clone(), Some(rules), self.autonomy.clone())
    }

    /// Attaches autonomy stop conditions for approve and send-back.
    #[must_use]
    pub fn with_autonomy(self: Arc<Self>, autonomy: Arc<AutonomyService>) -> Arc<Self> {
        self.rebuild(self.checkpoints.clone(), self.rules.clone(), Some(autonomy))
    }

    fn rebuild(
        &self,
        checkpoints: Option<Arc<CheckpointService>>,
        rules: Option<Arc<RulesService>>,
        autonomy: Option<Arc<AutonomyService>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            deps: self.deps.clone(),
            mailbox: Arc::clone(&self.mailbox),
            checkpoints,
            rules,
            autonomy,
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
        if let Some(autonomy) = &self.autonomy
            && let Err(err) = autonomy.on_task_done(done.id()).await
        {
            tracing::warn!(%err, "autonomy on_task_done failed");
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
            let body = format_send_back_body(&title, &comment);
            if let Err(err) = self
                .mailbox
                .send(
                    crate::ProjectScope::Project(project),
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
        self.note_review_correction(project, task_id, &comment)
            .await;
        if let Some(autonomy) = &self.autonomy
            && let Err(err) = autonomy.on_send_back(project, task_id).await
        {
            tracing::warn!(%err, "autonomy on_send_back failed");
        }
        Ok(task)
    }

    async fn note_review_correction(&self, project: ProjectId, task: TaskId, comment: &str) {
        let Some(rules) = &self.rules else {
            return;
        };
        if let Err(err) = rules.note_correction(project, task, comment).await {
            tracing::warn!(%err, "review correction rule proposal failed");
        }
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
        task.apply_at(command, self.deps.clock.now())?;
        crate::services::lookup::save_task(&self.deps, task).await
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
                crate::ProjectScope::Project(project),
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
        crate::services::lookup::not_found("task", id.to_string(), self.deps.tasks.get(id).await?)
    }
}
