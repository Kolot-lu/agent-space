//! Optional reviewer agent: queue, spawn, submit and cancel.

use super::REVIEWER_ROLE;
use crate::ports::{FeedRepo, ReviewRepo};
use crate::{
    AgentService, AppError, AppResult, AutonomyService, CheckpointService, Deps, MailboxService,
    ModelCatalogService, ProjectScope, ReviewService, RulesService, UsageService,
};
use kas_domain::{
    ProjectId, ReviewFinding, ReviewId, ReviewState, ReviewVerdict, Task, TaskId, TaskReviewRecord,
};
use std::sync::{Arc, Mutex};

/// MCP `submit_review` payload after parsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewSubmit {
    /// Reviewer verdict.
    pub verdict: ReviewVerdict,
    /// Summary text.
    pub summary: String,
    /// Findings.
    pub findings: Vec<ReviewFinding>,
}

/// Queues and runs one reviewer per project.
pub struct ReviewerService {
    pub(super) deps: Deps,
    pub(super) reviews: Arc<dyn ReviewRepo>,
    pub(super) feed: Arc<dyn FeedRepo>,
    pub(super) mailbox: Arc<MailboxService>,
    pub(super) autonomy: Arc<AutonomyService>,
    agents: Arc<Mutex<Option<Arc<AgentService>>>>,
    review: Arc<Mutex<Option<Arc<ReviewService>>>>,
    pub(super) catalog: Arc<Mutex<Option<Arc<ModelCatalogService>>>>,
    rules: Arc<Mutex<Option<Arc<RulesService>>>>,
    checkpoints: Arc<Mutex<Option<Arc<CheckpointService>>>>,
    usage: Arc<Mutex<Option<Arc<UsageService>>>>,
}

impl ReviewerService {
    /// Builds a service over stores, mailbox and autonomy.
    #[must_use]
    pub fn new(
        deps: Deps,
        reviews: Arc<dyn ReviewRepo>,
        feed: Arc<dyn FeedRepo>,
        mailbox: Arc<MailboxService>,
        autonomy: Arc<AutonomyService>,
    ) -> Arc<Self> {
        Arc::new(Self {
            deps,
            reviews,
            feed,
            mailbox,
            autonomy,
            agents: Arc::new(Mutex::new(None)),
            review: Arc::new(Mutex::new(None)),
            catalog: Arc::new(Mutex::new(None)),
            rules: Arc::new(Mutex::new(None)),
            checkpoints: Arc::new(Mutex::new(None)),
            usage: Arc::new(Mutex::new(None)),
        })
    }

    /// Binds usage so reviewer spawn can refuse an exceeded budget.
    pub fn bind_usage(&self, usage: Arc<UsageService>) {
        *lock(&self.usage) = Some(usage);
    }

    /// Binds services that exist after the agent graph.
    pub fn bind(
        self: &Arc<Self>,
        agents: Arc<AgentService>,
        review: Arc<ReviewService>,
        catalog: Arc<ModelCatalogService>,
        rules: Arc<RulesService>,
        checkpoints: Arc<CheckpointService>,
    ) {
        *lock(&self.agents) = Some(agents);
        *lock(&self.review) = Some(review);
        *lock(&self.catalog) = Some(catalog);
        *lock(&self.rules) = Some(rules);
        *lock(&self.checkpoints) = Some(checkpoints);
        super::listen::spawn(self);
    }

    pub(super) fn reviewer_bound_review(&self) -> Option<Arc<ReviewService>> {
        lock(&self.review).clone()
    }

    pub(super) fn rules(&self) -> Option<Arc<RulesService>> {
        lock(&self.rules).clone()
    }

    pub(super) fn checkpoints(&self) -> Option<Arc<CheckpointService>> {
        lock(&self.checkpoints).clone()
    }

    pub(super) fn agents(&self) -> AppResult<Arc<AgentService>> {
        lock(&self.agents)
            .clone()
            .ok_or_else(|| AppError::Runtime("reviewer agents not bound".into()))
    }

    pub(super) fn usage(&self) -> AppResult<Arc<UsageService>> {
        lock(&self.usage)
            .clone()
            .ok_or_else(|| AppError::Runtime("reviewer usage not bound".into()))
    }

    /// Called after a worker completes a task and the report is stored.
    pub async fn on_task_in_review(
        &self,
        task: &Task,
        author: kas_domain::AgentId,
    ) -> AppResult<()> {
        let snapshot = self.autonomy.get(task.project_id()).await?;
        if !snapshot.policy.reviewer().enabled() {
            return Ok(());
        }
        let loaded = crate::services::lookup::not_found(
            "agent",
            author.to_string(),
            self.deps.agents.get(author).await?,
        )?;
        if loaded.role().as_str() == REVIEWER_ROLE {
            return Ok(());
        }
        self.cancel_open_for_task(task.id()).await?;
        let record = TaskReviewRecord::new(
            ReviewId::from_uuid(self.deps.ids.next_uuid()),
            task.project_id(),
            task.id(),
            author,
            self.deps.clock.now(),
        );
        self.reviews.save(&record).await?;
        self.publish(task.project_id(), task.id());
        self.pump(task.project_id()).await
    }

    /// Starts the next pending review when none is running.
    pub async fn pump(&self, project: ProjectId) -> AppResult<()> {
        if self.reviews.running(project).await?.is_some() {
            return Ok(());
        }
        let Some(mut record) = self.reviews.next_pending(project).await? else {
            return Ok(());
        };
        let Some(reviewer) = self.ensure_reviewer(project, record.author()).await? else {
            return Ok(());
        };
        record.start(reviewer.id())?;
        self.reviews.save(&record).await?;
        self.publish(project, record.task());
        let task = crate::services::lookup::not_found(
            "task",
            record.task().to_string(),
            self.deps.tasks.get(record.task()).await?,
        )?;
        let prompt = self.review_prompt(&task).await;
        if let Err(err) = self
            .agents()?
            .send_input(ProjectScope::Owner, reviewer.id(), prompt)
            .await
        {
            record.requeue()?;
            self.reviews.save(&record).await?;
            self.publish(project, record.task());
            return Err(err);
        }
        Ok(())
    }

    /// Accepts a reviewer submission from MCP.
    pub async fn submit(
        &self,
        reviewer: kas_domain::AgentId,
        input: ReviewSubmit,
    ) -> AppResult<TaskReviewRecord> {
        let agent = crate::services::lookup::not_found(
            "agent",
            reviewer.to_string(),
            self.deps.agents.get(reviewer).await?,
        )?;
        let Some(mut record) = self.reviews.running(agent.project_id()).await? else {
            return Err(AppError::Validation("no running review".into()));
        };
        match record.state() {
            ReviewState::Running { reviewer: named } if *named == reviewer => {}
            _ => {
                return Err(AppError::Validation(
                    "submit_review is only accepted from the running reviewer".into(),
                ));
            }
        }
        record.complete(
            input.verdict,
            &input.summary,
            input.findings,
            self.deps.clock.now(),
        )?;
        self.reviews.save(&record).await?;
        self.publish(record.project(), record.task());
        self.post_done_feed(&record).await?;
        self.deliver_findings(&record, reviewer).await?;
        self.pump(record.project()).await?;
        Ok(record)
    }

    /// Latest review for `task`, if any.
    pub async fn latest_for_task(&self, task: TaskId) -> AppResult<Option<TaskReviewRecord>> {
        self.reviews.latest_for_task(task).await
    }

    /// Reviews of `task`, oldest first.
    pub async fn list_for_task(&self, task: TaskId) -> AppResult<Vec<TaskReviewRecord>> {
        self.reviews.list_for_task(task).await
    }

    /// True when the task has a Pending or Running review.
    pub async fn is_open(&self, task: TaskId) -> AppResult<bool> {
        Ok(self
            .reviews
            .latest_for_task(task)
            .await?
            .is_some_and(|record| record.state().is_open()))
    }

    /// Cancels open reviews of `task`. Running reviewers get a one-line input.
    pub async fn cancel_open_for_task(&self, task: TaskId) -> AppResult<()> {
        let now = self.deps.clock.now();
        for mut record in self.reviews.list_for_task(task).await? {
            if !record.state().is_open() {
                continue;
            }
            let running = match record.state() {
                ReviewState::Running { reviewer } => Some(*reviewer),
                _ => None,
            };
            record.cancel(now)?;
            self.reviews.save(&record).await?;
            self.publish(record.project(), record.task());
            if let Some(reviewer) = running
                && let Ok(agents) = self.agents()
            {
                let _ = agents
                    .send_input(ProjectScope::Owner, reviewer, "review cancelled".into())
                    .await;
            }
            self.pump(record.project()).await?;
        }
        Ok(())
    }

    pub(super) fn publish(&self, project: ProjectId, task: TaskId) {
        self.deps
            .bus
            .publish(crate::AppEvent::TaskReviewChanged { project, task });
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    crate::services::lock(mutex)
}
