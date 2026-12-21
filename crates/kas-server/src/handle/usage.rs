//! Token usage summary and standing-budget UI commands.

use super::{Handler, failure};
use crate::mapping;
use kas_app::ProjectScope;
use kas_protocol::{
    BudgetId, BudgetInputDto, CommandOutput, Outcome, ProjectId, UsageGroupDto, UsageWindowDto,
};

impl Handler {
    pub(super) async fn get_usage_summary(
        &self,
        project: Option<ProjectId>,
        window: UsageWindowDto,
        group: UsageGroupDto,
    ) -> Outcome {
        let project = match optional_project(project) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        match self
            .usage
            .summary(
                ProjectScope::Owner,
                project,
                mapping::window_in(window),
                mapping::group_in(group),
            )
            .await
        {
            Ok(summary) => Outcome::Success {
                output: CommandOutput::UsageSummary {
                    summary: mapping::usage_summary(&summary),
                },
            },
            Err(err) => failure(err),
        }
    }

    pub(super) async fn list_budgets(&self, project: Option<ProjectId>) -> Outcome {
        let project = match optional_project(project) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        match self.usage.budgets(ProjectScope::Owner, project).await {
            Ok(statuses) => Outcome::Success {
                output: CommandOutput::Budgets {
                    statuses: statuses.iter().map(mapping::budget_status).collect(),
                },
            },
            Err(err) => failure(err),
        }
    }

    pub(super) async fn save_budget(&self, input: BudgetInputDto) -> Outcome {
        let input = match mapping::budget_input_in(input) {
            Ok(input) => input,
            Err(error) => return Outcome::Failure { error },
        };
        match self.usage.save_budget(ProjectScope::Owner, input).await {
            Ok(budget) => Outcome::Success {
                output: CommandOutput::Budget {
                    budget: mapping::token_budget(&budget),
                },
            },
            Err(err) => failure(err),
        }
    }

    pub(super) async fn delete_budget(&self, id: BudgetId) -> Outcome {
        let id = match mapping::parse_budget_id(&id) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        match self.usage.delete_budget(ProjectScope::Owner, id).await {
            Ok(()) => Outcome::Success {
                output: CommandOutput::Done,
            },
            Err(err) => failure(err),
        }
    }
}

fn optional_project(
    project: Option<ProjectId>,
) -> Result<Option<kas_domain::ProjectId>, kas_protocol::ApiError> {
    match project {
        Some(id) => mapping::parse_project_id(&id).map(Some),
        None => Ok(None),
    }
}
