//! [`ReviewService`] approve, send-back and target resolution.

use super::approve;
use super::notes::format_send_back_body;
use super::types::{ApproveOutcome, RepoReview, ReviewTarget, TaskReview};
use crate::services::agent_worktree::{CheckoutResolution, resolve_agent_checkouts};
use crate::services::checkpoint::{CheckpointService, LABEL_SENT_BACK, maybe_auto_checkpoint};
use crate::services::task::refuse_cancelled;
use crate::{
    AppError, AppResult, AutonomyService, Deps, MailboxService, ProjectScope, RulesService,
};
use kas_domain::{
    MessageKind, ProjectId, Recipient, Sender, Task, TaskCommand, TaskId, TaskStatus,
};
use std::sync::{Arc, Mutex, Weak};

const SEND_BACK_COMMENT_MAX: usize = 4000;

/// Approves (and merges) or sends back tasks in Review.
pub struct ReviewService {
    pub(crate) deps: Deps,
    pub(super) mailbox: Arc<MailboxService>,
    pub(crate) checkpoints: Option<Arc<CheckpointService>>,
    rules: Option<Arc<RulesService>>,
    pub(crate) autonomy: Option<Arc<AutonomyService>>,
    pub(super) reviewer: Arc<Mutex<Option<Weak<crate::ReviewerService>>>>,
    pub(crate) merge_queue: Arc<Mutex<Option<Arc<crate::MergeQueueService>>>>,
    pub(crate) forge: Arc<Mutex<Option<Arc<crate::ForgeService>>>>,
    /// Held while a task is approved or cancelled, so a cancelled one never merges.
    pub(super) decisions: Arc<tokio::sync::Mutex<()>>,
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
            reviewer: Arc::new(Mutex::new(None)),
            merge_queue: Arc::new(Mutex::new(None)),
            forge: Arc::new(Mutex::new(None)),
            decisions: Arc::default(),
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
            reviewer: Arc::clone(&self.reviewer),
            merge_queue: Arc::clone(&self.merge_queue),
            forge: Arc::clone(&self.forge),
            decisions: Arc::clone(&self.decisions),
        })
    }

    /// Binds the optional reviewer so approve/send-back can gate and cancel reviews.
    pub fn bind_reviewer(&self, reviewer: Arc<crate::ReviewerService>) {
        *crate::services::lock(&self.reviewer) = Some(Arc::downgrade(&reviewer));
        // Only a weak edge is kept: the reviewer owns the services that call back into it.
        drop(reviewer);
    }

    pub(super) async fn reviewer_gate(&self, scope: ProjectScope, task: TaskId) -> AppResult<()> {
        let bound = crate::services::lock(&self.reviewer)
            .as_ref()
            .and_then(Weak::upgrade);
        let Some(reviewer) = bound else {
            return Ok(());
        };
        if !reviewer.is_open(task).await? {
            return Ok(());
        }
        if matches!(scope, ProjectScope::Project(_)) {
            return Err(AppError::Validation("review in progress".into()));
        }
        reviewer.cancel_open_for_task(task).await
    }

    /// Loads the task and a branch review when the assignee has a worktree.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the task is missing, or runtime/storage failures.
    pub async fn get(&self, scope: ProjectScope, task: TaskId) -> AppResult<TaskReview> {
        let task = self.load_task(scope, task).await?;
        let agent = task.assignee();
        let target = self.resolve_target(&task).await?;
        let may_include = match resolve_agent_checkouts(&self.deps, &task).await? {
            CheckoutResolution::Worktrees { checkouts, .. } => {
                crate::services::hand_in::may_include(&self.deps, &task, &checkouts).await?
            }
            _ => Vec::new(),
        };
        Ok(TaskReview {
            task,
            agent,
            target,
            may_include,
        })
    }

    /// Merges when needed and transitions Review → Done, or returns a refusal outcome.
    ///
    /// # Errors
    /// Returns [`AppError::Validation`] when the task is not in Review, or storage/runtime failures.
    pub async fn approve(&self, scope: ProjectScope, task_id: TaskId) -> AppResult<ApproveOutcome> {
        let _decision = self.decisions.lock().await;
        let task = self.load_task(scope, task_id).await?;
        refuse_cancelled(&task)?;
        if *task.status() != TaskStatus::Review {
            return Err(AppError::Validation(
                "task must be in review to approve".into(),
            ));
        }
        self.reviewer_gate(scope, task_id).await?;
        let target = self.resolve_target(&task).await?;
        let branch_target = match &target {
            ReviewTarget::Worktrees { repos } if repos.len() == 1 => {
                repos.first().map(|repo| repo.review.target.clone())
            }
            _ => None,
        };
        let outcome = approve::approve_target(self, &task, target).await?;
        let ApproveOutcome::Done { merges } = &outcome else {
            return Ok(outcome);
        };
        self.finish_done(scope, &task, merges, branch_target.as_deref())
            .await?;
        Ok(outcome)
    }

    /// Validates the comment, transitions Review → `InProgress`, and notifies assignee + coordinator.
    ///
    /// # Errors
    /// Returns [`AppError::Validation`] on bad comment or wrong status, or storage failures.
    pub async fn send_back(
        &self,
        scope: ProjectScope,
        task_id: TaskId,
        comment: String,
    ) -> AppResult<Task> {
        let comment = send_back_comment(&comment)?;
        let before = self.load_task(scope, task_id).await?;
        refuse_cancelled(&before)?;
        if *before.status() != TaskStatus::Review {
            return Err(AppError::Validation(
                "task must be in review to request changes".into(),
            ));
        }
        self.reviewer_gate(scope, task_id).await?;
        self.cancel_queued_task(task_id).await?;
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
            .transition(scope, task_id, TaskCommand::RequestChanges)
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

    pub(super) async fn resolve_target(&self, task: &Task) -> AppResult<ReviewTarget> {
        match resolve_agent_checkouts(&self.deps, task).await? {
            CheckoutResolution::NoAssignee => Ok(ReviewTarget::NoAssignee),
            CheckoutResolution::InPlace { .. } => Ok(ReviewTarget::InPlace),
            CheckoutResolution::Worktrees { checkouts, .. } => {
                let mut repos = Vec::with_capacity(checkouts.len());
                for paths in checkouts {
                    let review =
                        crate::services::hand_in::review_checkout(&self.deps, task, &paths).await?;
                    repos.push(RepoReview {
                        repo: paths.repo_id,
                        repo_name: paths.repo_name,
                        review,
                    });
                }
                Ok(ReviewTarget::Worktrees { repos })
            }
        }
    }

    /// Applies a command and persists without `TaskService` auto-checkpoints.
    pub(crate) async fn transition(
        &self,
        scope: ProjectScope,
        id: TaskId,
        command: TaskCommand,
    ) -> AppResult<Task> {
        let mut task = self.load_task(scope, id).await?;
        task.apply_at(command, self.deps.clock.now())?;
        crate::services::lookup::save_task(&self.deps, task).await
    }

    pub(crate) async fn load_task(&self, scope: ProjectScope, id: TaskId) -> AppResult<Task> {
        scope.check(crate::services::lookup::not_found(
            "task",
            id.to_string(),
            self.deps.tasks.get(id).await?,
        )?)
    }
}

fn send_back_comment(comment: &str) -> AppResult<String> {
    let comment = comment.trim().to_owned();
    if comment.is_empty() || comment.chars().count() > SEND_BACK_COMMENT_MAX {
        return Err(AppError::Validation(format!(
            "comment must be 1..={SEND_BACK_COMMENT_MAX} characters"
        )));
    }
    Ok(comment)
}
