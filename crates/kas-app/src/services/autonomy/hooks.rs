//! Stop-condition hooks: reports, send-backs, budget, permissions and task Done.

use super::service::AutonomyService;
use crate::AppResult;
use crate::services::lock;
use kas_domain::{
    AutonomyMode, AutonomyStopReason, ProjectId, Report, ReportOutcome, TaskId, TaskStatus,
};

impl AutonomyService {
    /// Counts consecutive failures for the report's task, or resets on Completed.
    ///
    /// # Errors
    /// Storage failures while loading policy or stopping.
    pub async fn on_report(&self, report: &Report) -> AppResult<()> {
        let Some(task) = report.task() else {
            return Ok(());
        };
        match report.outcome() {
            ReportOutcome::Completed => {
                self.clear_task(report.project(), task);
            }
            ReportOutcome::Failed | ReportOutcome::Crashed | ReportOutcome::Blocked => {
                self.bump_failure(report.project(), task).await?;
            }
        }
        Ok(())
    }

    /// A review send-back counts as one failure of `task`.
    ///
    /// # Errors
    /// Storage failures while loading policy or stopping.
    pub async fn on_send_back(&self, project: ProjectId, task: TaskId) -> AppResult<()> {
        self.bump_failure(project, task).await
    }

    /// Stops when token or time caps are reached. `force` skips the 30 s throttle.
    ///
    /// # Errors
    /// Storage failures while loading or stopping.
    pub async fn check_budget(&self, project: ProjectId, force: bool) -> AppResult<()> {
        if !force && !self.budget_due(project) {
            return Ok(());
        }
        self.mark_budget(project);
        let (policy, state) = self.load(project).await?;
        let Some(since) = state.since() else {
            return Ok(());
        };
        let (used, minutes) = self.tokens_and_minutes(project, since).await?;
        if let Some(limit) = policy.budget().max_tokens
            && used >= limit
        {
            self.apply_stop(project, AutonomyStopReason::BudgetTokens { used, limit })
                .await?;
            return Ok(());
        }
        if let Some(limit) = policy.budget().max_minutes
            && minutes >= limit
        {
            self.apply_stop(project, AutonomyStopReason::BudgetTime { minutes })
                .await?;
        }
        Ok(())
    }

    /// Stops because the coordinator may not answer `request`.
    ///
    /// # Errors
    /// Storage failures while stopping.
    pub async fn permission_unanswerable(
        &self,
        project: ProjectId,
        request: kas_domain::PermissionRequestId,
    ) -> AppResult<()> {
        self.apply_stop(
            project,
            AutonomyStopReason::UnanswerablePermission { request },
        )
        .await?;
        Ok(())
    }

    /// Semi: last task of the phase Done → phase finished. Any mode: all tasks Done → plan finished.
    ///
    /// # Errors
    /// Task lookup or storage failures.
    pub async fn on_task_done(&self, task: TaskId) -> AppResult<()> {
        let task = crate::services::lookup::not_found(
            "task",
            task.to_string(),
            self.deps.tasks.get(task).await?,
        )?;
        let project = task.project_id();
        let (policy, state) = self.load(project).await?;
        if state.is_stopped() {
            return Ok(());
        }
        let mut tasks = self.deps.tasks.list_by_project(project).await?;
        tasks.retain(|row| *row.status() != TaskStatus::Cancelled);
        if !tasks.is_empty() && tasks.iter().all(|row| *row.status() == TaskStatus::Done) {
            self.apply_stop(project, AutonomyStopReason::PlanFinished)
                .await?;
            return Ok(());
        }
        if policy.mode() != AutonomyMode::Semi {
            return Ok(());
        }
        let Some(phase) = task.phase_id() else {
            return Ok(());
        };
        let phase_tasks: Vec<_> = tasks
            .iter()
            .filter(|row| row.phase_id() == Some(phase))
            .collect();
        if !phase_tasks.is_empty()
            && phase_tasks
                .iter()
                .all(|row| *row.status() == TaskStatus::Done)
        {
            self.apply_stop(project, AutonomyStopReason::PhaseFinished { phase })
                .await?;
        }
        Ok(())
    }

    async fn bump_failure(&self, project: ProjectId, task: TaskId) -> AppResult<()> {
        let (policy, state) = self.load(project).await?;
        if state.is_stopped() {
            return Ok(());
        }
        let count = {
            let mut map = lock(&self.failures);
            let entry = map.entry((project, task)).or_insert(0);
            *entry = entry.saturating_add(1);
            *entry
        };
        if count >= policy.max_consecutive_failures() {
            self.apply_stop(
                project,
                AutonomyStopReason::RepeatedFailures { task, count },
            )
            .await?;
        }
        Ok(())
    }

    fn clear_task(&self, project: ProjectId, task: TaskId) {
        lock(&self.failures).remove(&(project, task));
    }
}
