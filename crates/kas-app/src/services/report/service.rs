//! [`ReportService`]: submit reports, complete tasks, record failures, post feed status.

use super::format::feed_digest;
use crate::ports::{FeedRepo, ReportRepo};
use crate::{
    AppError, AppEvent, AppResult, AutonomyService, Deps, MailboxService, ProjectScope,
    TaskService, UsageService,
};
use kas_domain::{
    Agent, AgentId, AgentKind, FeedEntry, FeedEntryId, FeedKind, MessageKind, NewReport, ProjectId,
    Recipient, Report, ReportId, ReportOutcome, Sender, Task, TaskId,
};
use std::sync::Arc;

/// Arguments of worker `complete_task`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompleteArgs {
    /// The task reported on; `None` takes the agent's current one.
    pub task: Option<TaskId>,
    /// Summary of the work done.
    pub summary: String,
    /// Files the worker listed as changed.
    pub files_changed: Vec<String>,
    /// Learnings captured with the report.
    pub learnings: Vec<String>,
    /// Blocker text; `Some` moves the report to [`ReportOutcome::Blocked`].
    pub blockers: Option<String>,
}

/// What `complete_task` did with the report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Completion {
    /// The task went to review and the report is stored on it. The note says when the
    /// earlier handed-in commit was kept.
    Filed(Box<Task>, Box<Report>, Option<String>),
    /// The agent has no open task, so the text went to the coordinator as plain mail.
    NoOpenTask {
        /// `false` when the project has no coordinator to read it.
        delivered: bool,
    },
}

impl Completion {
    /// The task and report, unless there was no open task.
    #[must_use]
    pub fn filed(self) -> Option<(Task, Report)> {
        match self {
            Self::Filed(task, report, _) => Some((*task, *report)),
            Self::NoOpenTask { .. } => None,
        }
    }
}

/// Stores reports, appends feed lines and delivers the coordinator handoff.
#[derive(Clone)]
pub struct ReportService {
    pub(super) deps: Deps,
    reports: Arc<dyn ReportRepo>,
    feed: Arc<dyn FeedRepo>,
    mailbox: Arc<MailboxService>,
    tasks: TaskService,
    pub(super) autonomy: Arc<std::sync::Mutex<Option<Arc<AutonomyService>>>>,
    pub(super) usage: Arc<std::sync::Mutex<Option<Arc<UsageService>>>>,
    pub(super) reviewer: Arc<std::sync::Mutex<Option<std::sync::Weak<crate::ReviewerService>>>>,
}

impl ReportService {
    /// Builds a service over shared deps, report/feed stores, mailbox and tasks.
    #[must_use]
    pub fn new(
        deps: Deps,
        reports: Arc<dyn ReportRepo>,
        feed: Arc<dyn FeedRepo>,
        mailbox: Arc<MailboxService>,
        tasks: TaskService,
    ) -> Self {
        Self {
            deps,
            reports,
            feed,
            mailbox,
            tasks,
            autonomy: Arc::new(std::sync::Mutex::new(None)),
            usage: Arc::new(std::sync::Mutex::new(None)),
            reviewer: Arc::new(std::sync::Mutex::new(None)),
        }
    }

    /// Same stores and mailbox, with `tasks` used for [`Self::complete_task`].
    #[must_use]
    pub fn with_tasks(mut self, tasks: TaskService) -> Self {
        self.tasks = tasks;
        self
    }

    /// Validates, saves, feeds and delivers a report to the coordinator.
    /// Missing coordinator: the report and feed line are still stored.
    /// # Errors
    /// Domain validation, storage, or mailbox failures.
    pub async fn submit(&self, input: NewReport) -> AppResult<Report> {
        let id = ReportId::from_uuid(self.deps.ids.next_uuid());
        let built = Report::new(input, id, self.deps.clock.now())?;
        let report = crate::services::secrets::mask_report(&self.deps, built).await?;
        self.reports.save(&report).await?;
        self.deps.bus.publish(AppEvent::ReportCreated {
            report: report.clone(),
        });
        let entry = self.append_report_feed(&report).await?;
        self.deps.bus.publish(AppEvent::FeedAppended {
            entry: entry.clone(),
        });
        self.deliver_to_coordinator(&report).await?;
        self.after_submit(&report).await;
        Ok(report)
    }

    /// Completes the agent's task (the named or the current one), then submits a Completed or
    /// Blocked report. Without an open task the text still reaches the coordinator.
    /// # Errors
    /// [`crate::AppError::NotFound`] for a task not assigned to the agent,
    /// [`crate::AppError::Conflict`] when none is named and several could be meant, invalid
    /// report input, or gate or domain failures from [`TaskService::complete`].
    pub async fn complete_task(&self, agent: AgentId, args: CompleteArgs) -> AppResult<Completion> {
        let loaded = self.load_agent(agent).await?;
        let Some(assigned) = self.report_task(&loaded, args.task).await? else {
            let delivered = self.deliver_unfiled(&loaded, args).await?;
            return Ok(Completion::NoOpenTask { delivered });
        };
        let outcome = if args.blockers.is_some() {
            ReportOutcome::Blocked
        } else {
            ReportOutcome::Completed
        };
        let project = loaded.project_id();
        let draft = NewReport {
            project,
            agent,
            task: Some(assigned.id()),
            outcome,
            summary: args.summary.clone(),
            files_changed: args.files_changed,
            learnings: args.learnings,
            blockers: args.blockers,
        };
        draft.validate()?;
        let summary =
            crate::services::secrets::mask_project_text(&self.deps, project, args.summary).await?;
        let (task, kept) = self
            .tasks
            .complete_noting(
                crate::ProjectScope::Project(project),
                assigned.id(),
                summary,
            )
            .await?;
        let report = self.submit(draft).await?;
        let reviewer = self.reviewer();
        if outcome == ReportOutcome::Completed
            && let Some(reviewer) = reviewer
            && let Err(err) = reviewer.on_task_in_review(&task, agent).await
        {
            tracing::warn!(%err, "reviewer on_task_in_review failed");
        }
        Ok(Completion::Filed(Box::new(task), Box::new(report), kept))
    }

    async fn deliver_unfiled(&self, agent: &Agent, args: CompleteArgs) -> AppResult<bool> {
        if args.summary.trim().is_empty() {
            return Err(AppError::Validation("summary is empty".into()));
        }
        let text = match args.blockers {
            Some(blockers) => format!("{}\nBlockers: {blockers}", args.summary),
            None => args.summary,
        };
        let project = agent.project_id();
        let text = crate::services::secrets::mask_project_text(&self.deps, project, text).await?;
        self.mail_coordinator(project, agent.id(), format!("No open task. {text}"))
            .await
    }

    /// Records Failed or Crashed when the agent has an assigned task in progress.
    ///
    /// Task status is left unchanged. Agents without an in-progress task produce no report.
    ///
    /// # Errors
    /// Agent lookup, storage, or submit failures.
    pub async fn agent_failed(
        &self,
        agent: AgentId,
        error: String,
        crashed: bool,
    ) -> AppResult<Option<Report>> {
        let loaded = self.load_agent(agent).await?;
        let reviewer = self.reviewer();
        if let Some(reviewer) = reviewer
            && let Err(err) = reviewer.on_reviewer_failed(agent).await
        {
            tracing::warn!(%err, "reviewer crash requeue failed");
        }
        let Some(task) = self.in_progress_task(agent, loaded.project_id()).await? else {
            return Ok(None);
        };
        let outcome = if crashed {
            ReportOutcome::Crashed
        } else {
            ReportOutcome::Failed
        };
        let summary = if error.trim().is_empty() {
            if crashed {
                "process exited".to_owned()
            } else {
                "agent failed".to_owned()
            }
        } else {
            error
        };
        let report = self
            .submit(NewReport {
                project: loaded.project_id(),
                agent,
                task: Some(task.id()),
                outcome,
                summary,
                files_changed: Vec::new(),
                learnings: Vec::new(),
                blockers: None,
            })
            .await?;
        Ok(Some(report))
    }

    /// Appends a coordinator status line to the project feed.
    ///
    /// # Errors
    /// Feed text validation or storage failures.
    pub async fn post_status(
        &self,
        project: ProjectId,
        author: AgentId,
        text: String,
    ) -> AppResult<FeedEntry> {
        crate::services::feed::append_feed_line(
            &self.deps,
            self.feed.as_ref(),
            project,
            FeedKind::Status,
            Some(author),
            &text,
            true,
        )
        .await
    }

    /// Newest feed entries, optionally older than `before`.
    ///
    /// # Errors
    /// Storage failures from the feed repository.
    pub async fn list_feed(
        &self,
        project: ProjectId,
        before: Option<FeedEntryId>,
        limit: usize,
    ) -> AppResult<Vec<FeedEntry>> {
        self.feed.list(project, before, limit).await
    }

    /// Reports for a project, or for one task when `task` is set.
    ///
    /// # Errors
    /// Storage failures from the report repository.
    pub async fn list_reports(
        &self,
        project: ProjectId,
        task: Option<TaskId>,
        limit: usize,
    ) -> AppResult<Vec<Report>> {
        match task {
            Some(task) => {
                let loaded = crate::services::lookup::not_found(
                    "task",
                    task.to_string(),
                    self.deps.tasks.get(task).await?,
                )?;
                ProjectScope::Project(project).check_ref(&loaded)?;
                let mut rows = self.reports.list_by_task(task).await?;
                rows.truncate(limit);
                Ok(rows)
            }
            None => self.reports.list_by_project(project, limit).await,
        }
    }

    /// Newest stored report for `agent`, or `None`.
    pub async fn last_for_agent(
        &self,
        scope: ProjectScope,
        agent: AgentId,
    ) -> AppResult<Option<Report>> {
        let loaded = scope.check(self.load_agent(agent).await?)?;
        self.reports.latest_by_agent(loaded.id()).await
    }

    async fn append_report_feed(&self, report: &Report) -> AppResult<FeedEntry> {
        crate::services::feed::append_feed_line(
            &self.deps,
            self.feed.as_ref(),
            report.project(),
            FeedKind::Report {
                report: report.id(),
            },
            Some(report.agent()),
            &feed_digest(report),
            false,
        )
        .await
    }

    async fn deliver_to_coordinator(&self, report: &Report) -> AppResult<()> {
        let body = self.coordinator_report_body(report).await;
        self.mail_coordinator(report.project(), report.agent(), body)
            .await?;
        Ok(())
    }

    /// Sends a handoff from `from`; `false` when the project has no coordinator.
    async fn mail_coordinator(
        &self,
        project: ProjectId,
        from: AgentId,
        body: String,
    ) -> AppResult<bool> {
        let agents = self.deps.agents.list_by_project(project).await?;
        let Some(coordinator) = agents
            .into_iter()
            .find(|agent| agent.kind() == AgentKind::Coordinator)
        else {
            return Ok(false);
        };
        self.mailbox
            .send(
                crate::ProjectScope::Project(project),
                project,
                Sender::Agent { id: from },
                Recipient::Agent {
                    id: coordinator.id(),
                },
                MessageKind::Handoff,
                "task-report".into(),
                body,
                None,
            )
            .await?;
        Ok(true)
    }
}
