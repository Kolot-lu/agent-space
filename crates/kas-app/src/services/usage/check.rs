//! Budget crossing, feed lines, pause and spawn refusal.

use super::UsageService;
use crate::services::feed::append_feed_line;
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{
    Agent, AgentStatus, BudgetLevel, BudgetScope, BudgetStatus, FeedKind, ProjectId, RoleName,
    TaskId, TokenBudget,
};

impl UsageService {
    /// Recomputes budgets that cover `project`. Throttled unless `force`.
    ///
    /// # Errors
    /// Storage failures while loading budgets or usage.
    pub async fn check_budgets(&self, project: ProjectId, force: bool) -> AppResult<()> {
        if !self.check_due(project, force) {
            return Ok(());
        }
        self.mark_check(project);
        let budgets = self.repo.list_budgets(Some(project)).await?;
        for budget in budgets {
            self.evaluate(project, &budget).await?;
        }
        Ok(())
    }

    /// Refuses a spawn when any covering budget is already exceeded.
    ///
    /// # Errors
    /// [`AppError::Validation`] naming the budget, or storage failures.
    pub async fn ensure_spawn_allowed(
        &self,
        project: ProjectId,
        role: RoleName,
        task: Option<TaskId>,
    ) -> AppResult<()> {
        let budgets = self.repo.list_budgets(Some(project)).await?;
        for budget in budgets {
            if !covers_spawn(&budget, project, &role, task) {
                continue;
            }
            let status = self.status_for(&budget).await?;
            if status.level() == BudgetLevel::Exceeded {
                return Err(AppError::Validation(format!(
                    "token budget {} is exceeded",
                    describe_scope(budget.scope())
                )));
            }
        }
        Ok(())
    }

    async fn evaluate(&self, project: ProjectId, budget: &TokenBudget) -> AppResult<()> {
        let status = self.status_for(budget).await?;
        if status.level() == BudgetLevel::Ok {
            return Ok(());
        }
        let announced = self.repo.warned(budget.id(), status.period_start()).await?;
        if announced.is_some_and(|level| level >= status.level()) {
            if status.level() == BudgetLevel::Exceeded {
                self.pause_scope(budget).await?;
            }
            return Ok(());
        }
        if announced != Some(BudgetLevel::Warning) && status.level() >= BudgetLevel::Warning {
            self.announce(project, &status, BudgetLevel::Warning)
                .await?;
        }
        if status.level() == BudgetLevel::Exceeded {
            self.announce(project, &status, BudgetLevel::Exceeded)
                .await?;
            self.pause_scope(budget).await?;
        }
        Ok(())
    }

    async fn announce(
        &self,
        project: ProjectId,
        status: &BudgetStatus,
        level: BudgetLevel,
    ) -> AppResult<()> {
        let already = self
            .repo
            .warned(status.budget().id(), status.period_start())
            .await?;
        if already.is_some_and(|seen| seen >= level) {
            return Ok(());
        }
        self.repo
            .set_warned(status.budget().id(), status.period_start(), level)
            .await?;
        let event_status = BudgetStatus::new(
            status.budget().clone(),
            status.used(),
            status.period_start(),
        );
        self.deps.bus.publish(crate::AppEvent::UsageBudget {
            project,
            status: event_status,
        });
        let text = feed_text(status);
        append_feed_line(
            &self.deps,
            self.feed.as_ref(),
            project,
            FeedKind::Status,
            None,
            &text,
            true,
        )
        .await?;
        Ok(())
    }

    async fn pause_scope(&self, budget: &TokenBudget) -> AppResult<()> {
        let Some(agents) = self.agents() else {
            return Ok(());
        };
        let targets = agents_in_scope(&self.deps, budget).await?;
        for agent in targets {
            if !pausable(agent.status()) {
                continue;
            }
            if let Err(err) = agents
                .pause(ProjectScope::Project(agent.project_id()), agent.id())
                .await
            {
                tracing::warn!(agent_id = %agent.id(), %err, "budget pause failed");
            }
        }
        Ok(())
    }
}

fn covers_spawn(
    budget: &TokenBudget,
    project: ProjectId,
    role: &RoleName,
    task: Option<TaskId>,
) -> bool {
    match budget.scope() {
        BudgetScope::AllProjects => true,
        BudgetScope::Project(id) => *id == project,
        BudgetScope::Role(id, budget_role) => *id == project && budget_role == role,
        BudgetScope::Task(id) => task == Some(*id),
    }
}

async fn agents_in_scope(deps: &crate::Deps, budget: &TokenBudget) -> AppResult<Vec<Agent>> {
    let projects = match budget.scope() {
        BudgetScope::AllProjects => deps.projects.list().await?,
        BudgetScope::Project(project) | BudgetScope::Role(project, _) => {
            crate::services::lookup::load_project(deps, *project)
                .await
                .map(|row| vec![row])?
        }
        BudgetScope::Task(task) => {
            let Some(row) = deps.tasks.get(*task).await? else {
                return Ok(Vec::new());
            };
            crate::services::lookup::load_project(deps, row.project_id())
                .await
                .map(|project| vec![project])?
        }
    };
    let mut out = Vec::new();
    for project in projects {
        for agent in deps.agents.list_by_project(project.id()).await? {
            if agent_matches(deps, budget, &agent).await? {
                out.push(agent);
            }
        }
    }
    Ok(out)
}

async fn agent_matches(deps: &crate::Deps, budget: &TokenBudget, agent: &Agent) -> AppResult<bool> {
    Ok(match budget.scope() {
        BudgetScope::AllProjects => true,
        BudgetScope::Project(project) => agent.project_id() == *project,
        BudgetScope::Role(project, role) => agent.project_id() == *project && agent.role() == role,
        BudgetScope::Task(task) => deps
            .tasks
            .get(*task)
            .await?
            .is_some_and(|row| row.assignee() == Some(agent.id())),
    })
}

fn pausable(status: &AgentStatus) -> bool {
    matches!(
        status,
        AgentStatus::Running | AgentStatus::WaitingPermission | AgentStatus::WaitingLimit { .. }
    )
}

pub(super) fn describe_scope(scope: &BudgetScope) -> String {
    match scope {
        BudgetScope::AllProjects => "all projects".into(),
        BudgetScope::Project(id) => format!("project {id}"),
        BudgetScope::Role(_, role) => format!("role {}", role.as_str()),
        BudgetScope::Task(id) => format!("task {id}"),
    }
}

fn feed_text(status: &BudgetStatus) -> String {
    let period = match status.budget().period() {
        kas_domain::BudgetPeriod::Day => "daily",
        kas_domain::BudgetPeriod::Week => "weekly",
        kas_domain::BudgetPeriod::Month => "monthly",
        kas_domain::BudgetPeriod::Total => "total",
    };
    format!(
        "{} is at {:.0} % of its {period} token budget",
        describe_scope(status.budget().scope()),
        status.percent()
    )
}
