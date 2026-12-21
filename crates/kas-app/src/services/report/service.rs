//! [`ReportService`]: submit reports, complete tasks, record failures, post feed status.

use super::format::feed_digest;
use crate::ports::{FeedRepo, ReportRepo};
use crate::{
    AppEvent, AppResult, AutonomyService, Deps, MailboxService, ProjectScope, TaskService,
    UsageService,
};
use kas_domain::{
    AgentId, AgentKind, FeedEntry, FeedEntryId, FeedKind, MessageKind, NewReport, ProjectId,
    Recipient, Report, ReportId, ReportOutcome, Sender, Task, TaskId,
};
use std::sync::Arc;

/// Arguments of worker `complete_task`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompleteArgs {
    /// Summary of the work done.
    pub summary: String,
    /// Files the worker listed as changed.
    pub files_changed: Vec<String>,
    /// Learnings captured with the report.
    pub learnings: Vec<String>,
    /// Blocker text; `Some` moves the report to [`ReportOutcome::Blocked`].
    pub blockers: Option<String>,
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
    pub(super) reviewer: Arc<std::sync::Mutex<Option<Arc<crate::ReviewerService>>>>,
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
        let report = crate::services::secrets::mask_report(&self.deps, built).await;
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

    /// Completes the agent's assigned task, then submits a Completed or Blocked report.
    /// # Errors
    /// [`crate::AppError::NotFound`] when the agent has no assigned task; invalid report input;
    /// gate or domain failures from [`TaskService::complete`].
    pub async fn complete_task(
        &self,
        agent: AgentId,
        args: CompleteArgs,
    ) -> AppResult<(Task, Report)> {
        let assigned = self.assigned_task(agent).await?;
        let outcome = if args.blockers.is_some() {
            ReportOutcome::Blocked
        } else {
            ReportOutcome::Completed
        };
        let draft = NewReport {
            project: assigned.project_id(),
            agent,
            task: Some(assigned.id()),
            outcome,
            summary: args.summary.clone(),
            files_changed: args.files_changed,
            learnings: args.learnings,
            blockers: args.blockers,
        };
        draft.validate()?;
        let project = assigned.project_id();
        let summary =
            crate::services::secrets::mask_project_text(&self.deps, project, args.summary).await;
        let task = self
            .tasks
            .complete(
                crate::ProjectScope::Project(assigned.project_id()),
                assigned.id(),
                summary,
            )
            .await?;
        let report = self.submit(draft).await?;
        let reviewer = crate::services::lock(&self.reviewer).clone();
        if outcome == ReportOutcome::Completed
            && let Some(reviewer) = reviewer
            && let Err(err) = reviewer.on_task_in_review(&task, agent).await
        {
            tracing::warn!(%err, "reviewer on_task_in_review failed");
        }
        Ok((task, report))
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
        let reviewer = crate::services::lock(&self.reviewer).clone();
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
        let agents = self.deps.agents.list_by_project(report.project()).await?;
        let Some(coordinator) = agents
            .into_iter()
            .find(|agent| agent.kind() == AgentKind::Coordinator)
        else {
            return Ok(());
        };
        self.mailbox
            .send(
                crate::ProjectScope::Project(report.project()),
                report.project(),
                Sender::Agent { id: report.agent() },
                Recipient::Agent {
                    id: coordinator.id(),
                },
                MessageKind::Handoff,
                "task-report".into(),
                self.coordinator_report_body(report).await,
                None,
            )
            .await?;
        Ok(())
    }
}
