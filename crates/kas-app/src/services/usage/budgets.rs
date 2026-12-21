//! Standing budget reads and user-path writes.

use super::summary::scoped_project;
use super::{BudgetInput, UsageService, status_of};
use crate::ports::UsageFilter;
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{BudgetId, BudgetScope, BudgetStatus, ProjectId, TokenBudget};

impl UsageService {
    /// Status of every budget visible in `scope`.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the scope cannot see `project`, or storage failures.
    pub async fn budgets(
        &self,
        scope: ProjectScope,
        project: Option<ProjectId>,
    ) -> AppResult<Vec<BudgetStatus>> {
        let project = scoped_project(scope, project)?;
        if matches!(scope, ProjectScope::Project(_)) && project.is_none() {
            return Err(AppError::Validation("project is required".into()));
        }
        if let Some(id) = project {
            crate::services::lookup::load_project(&self.deps, id).await?;
        }
        let rows = self.repo.list_budgets(project).await?;
        let mut out = Vec::new();
        for budget in rows {
            out.push(self.status_for(&budget).await?);
        }
        Ok(out)
    }

    /// Creates or replaces a budget. User path only.
    ///
    /// # Errors
    /// Validation, scope, or storage failures.
    pub async fn save_budget(
        &self,
        scope: ProjectScope,
        input: BudgetInput,
    ) -> AppResult<TokenBudget> {
        self.guard_scope(scope, &input.scope).await?;
        let id = input
            .id
            .unwrap_or_else(|| BudgetId::from_uuid(self.deps.ids.next_uuid()));
        let budget = TokenBudget::new(id, input.scope, input.period, input.max_tokens)?;
        self.repo.save_budget(&budget).await?;
        if let Some(project) = budget_project(&self.deps, &budget).await? {
            self.check_budgets(project, true).await?;
        } else {
            for project in self.deps.projects.list().await? {
                self.check_budgets(project.id(), true).await?;
            }
        }
        Ok(budget)
    }

    /// Deletes a budget. User path only.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when missing or out of scope, or storage failures.
    pub async fn delete_budget(&self, scope: ProjectScope, id: BudgetId) -> AppResult<()> {
        let budget = crate::services::lookup::not_found(
            "budget",
            id.to_string(),
            self.repo.get_budget(id).await?,
        )?;
        self.guard_scope(scope, budget.scope()).await?;
        self.repo.delete_budget(id).await
    }

    pub(super) async fn status_for(&self, budget: &TokenBudget) -> AppResult<BudgetStatus> {
        let start = budget.window_start(self.now(), self.offset);
        let used = self
            .repo
            .sum(filter_for(budget, start, self.offset))
            .await?;
        Ok(status_of(budget.clone(), used, start))
    }

    async fn guard_scope(&self, scope: ProjectScope, budget: &BudgetScope) -> AppResult<()> {
        match (scope, budget) {
            (_, BudgetScope::AllProjects) if !matches!(scope, ProjectScope::Owner) => {
                Err(AppError::NotFound {
                    entity: "budget",
                    id: "all".into(),
                })
            }
            (ProjectScope::Owner, _) => Ok(()),
            (
                ProjectScope::Project(id),
                BudgetScope::Project(project) | BudgetScope::Role(project, _),
            ) if *project == id => Ok(()),
            (ProjectScope::Project(id), BudgetScope::Task(task)) => {
                let loaded = crate::services::lookup::not_found(
                    "task",
                    task.to_string(),
                    self.deps.tasks.get(*task).await?,
                )?;
                if loaded.project_id() == id {
                    Ok(())
                } else {
                    Err(AppError::NotFound {
                        entity: "budget",
                        id: task.to_string(),
                    })
                }
            }
            (ProjectScope::Project(_), _) => Err(AppError::NotFound {
                entity: "budget",
                id: "foreign".into(),
            }),
        }
    }
}

pub(super) async fn budget_project(
    deps: &crate::Deps,
    budget: &TokenBudget,
) -> AppResult<Option<ProjectId>> {
    match budget.scope() {
        BudgetScope::AllProjects => Ok(None),
        BudgetScope::Project(project) | BudgetScope::Role(project, _) => Ok(Some(*project)),
        BudgetScope::Task(task) => Ok(deps.tasks.get(*task).await?.map(|row| row.project_id())),
    }
}

pub(super) fn filter_for(
    budget: &TokenBudget,
    since: time::OffsetDateTime,
    offset: time::UtcOffset,
) -> UsageFilter {
    let (project, task, role) = match budget.scope() {
        BudgetScope::AllProjects => (None, None, None),
        BudgetScope::Project(project) => (Some(*project), None, None),
        BudgetScope::Role(project, role) => (Some(*project), None, Some(role.clone())),
        BudgetScope::Task(task) => (None, Some(*task), None),
    };
    UsageFilter {
        project,
        since,
        task,
        role,
        offset,
    }
}
