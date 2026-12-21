//! Coordinator hint lines for Warning and Exceeded standing budgets.

use super::UsageService;
use super::check::describe_scope;
use crate::ProjectScope;
use kas_domain::{BudgetLevel, ProjectId};

impl UsageService {
    /// One hint line per Warning or Exceeded budget of `project`.
    ///
    /// # Errors
    /// Storage failures while loading budgets or usage.
    pub async fn hint_lines(&self, project: ProjectId) -> crate::AppResult<Vec<String>> {
        let statuses = self.budgets(ProjectScope::Owner, Some(project)).await?;
        Ok(statuses
            .into_iter()
            .filter(|status| status.level() != BudgetLevel::Ok)
            .map(|status| {
                format!(
                    "token budget {} at {:.0} % — prefer smaller models or fewer parallel workers",
                    describe_scope(status.budget().scope()),
                    status.percent()
                )
            })
            .collect())
    }
}
