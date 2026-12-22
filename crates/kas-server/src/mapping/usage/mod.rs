//! Usage summary and standing-budget mapping. Tokens only.

use super::agent::token_usage;
use super::ids::{parse_project_id, parse_task_id, project_id_out};
use super::settings::role_name_in;
use super::time::unix_millis;
use kas_app::{BudgetInput, UsageSummary};
use kas_domain::{
    BudgetId, BudgetLevel, BudgetPeriod, BudgetScope, BudgetStatus, DailyTokens, TokenBudget,
    UsageGroup, UsageRow, UsageWindow,
};
use kas_protocol::{
    ApiError, BudgetInputDto, BudgetLevelDto, BudgetPeriodDto, BudgetScopeDto, BudgetStatusDto,
    DailyTokensDto, ErrorCode, TokenBudgetDto, UsageGroupDto, UsageRowDto, UsageSummaryDto,
    UsageWindowDto,
};

/// Maps a usage summary onto the wire DTO.
#[must_use]
pub(crate) fn usage_summary(summary: &UsageSummary) -> UsageSummaryDto {
    UsageSummaryDto {
        today: summary.today,
        this_week: summary.this_week,
        rows: summary.rows.iter().map(usage_row).collect(),
        daily: summary.daily.iter().map(daily_tokens).collect(),
        output_raw_bytes: summary.output.raw_bytes,
        output_delivered_bytes: summary.output.delivered_bytes,
    }
}

fn usage_row(row: &UsageRow) -> UsageRowDto {
    UsageRowDto {
        key: row.key().to_owned(),
        label: row.label().to_owned(),
        tokens: token_usage(row.tokens()),
        share_percent: row.share_percent(),
    }
}

fn daily_tokens(day: &DailyTokens) -> DailyTokensDto {
    DailyTokensDto {
        day: day.day().to_string(),
        total: day.total(),
    }
}

/// Maps a window DTO onto the domain window.
#[must_use]
pub(crate) fn window_in(window: UsageWindowDto) -> UsageWindow {
    match window {
        UsageWindowDto::Today => UsageWindow::Today,
        UsageWindowDto::Last7Days => UsageWindow::Last7Days,
        UsageWindowDto::ThisWeek => UsageWindow::ThisWeek,
        UsageWindowDto::ThisMonth => UsageWindow::ThisMonth,
        UsageWindowDto::All => UsageWindow::All,
    }
}

/// Maps a group DTO onto the domain group.
#[must_use]
pub(crate) fn group_in(group: UsageGroupDto) -> UsageGroup {
    match group {
        UsageGroupDto::Project => UsageGroup::Project,
        UsageGroupDto::Role => UsageGroup::Role,
        UsageGroupDto::Agent => UsageGroup::Agent,
        UsageGroupDto::Task => UsageGroup::Task,
        UsageGroupDto::Model => UsageGroup::Model,
    }
}

/// Maps a budget status onto the wire DTO.
#[must_use]
pub(crate) fn budget_status(status: &BudgetStatus) -> BudgetStatusDto {
    BudgetStatusDto {
        budget: token_budget(status.budget()),
        used: status.used(),
        percent: status.percent(),
        level: budget_level(status.level()),
        period_start: unix_millis(status.period_start()),
    }
}

/// Maps a stored budget onto the wire DTO.
#[must_use]
pub(crate) fn token_budget(budget: &TokenBudget) -> TokenBudgetDto {
    TokenBudgetDto {
        id: kas_protocol::BudgetId::new(budget.id().to_string()),
        scope: budget_scope(budget.scope()),
        period: budget_period(budget.period()),
        max_tokens: budget.max_tokens(),
    }
}

fn budget_scope(scope: &BudgetScope) -> BudgetScopeDto {
    match scope {
        BudgetScope::AllProjects => BudgetScopeDto::AllProjects,
        BudgetScope::Project(project) => BudgetScopeDto::Project {
            project: project_id_out(*project),
        },
        BudgetScope::Role(project, role) => BudgetScopeDto::Role {
            project: project_id_out(*project),
            role: role.as_str().to_owned(),
        },
        BudgetScope::Task(task) => BudgetScopeDto::Task {
            task: kas_protocol::TaskId::new(task.to_string()),
        },
    }
}

fn budget_period(period: BudgetPeriod) -> BudgetPeriodDto {
    match period {
        BudgetPeriod::Day => BudgetPeriodDto::Day,
        BudgetPeriod::Week => BudgetPeriodDto::Week,
        BudgetPeriod::Month => BudgetPeriodDto::Month,
        BudgetPeriod::Total => BudgetPeriodDto::Total,
    }
}

fn budget_level(level: BudgetLevel) -> BudgetLevelDto {
    match level {
        BudgetLevel::Ok => BudgetLevelDto::Ok,
        BudgetLevel::Warning => BudgetLevelDto::Warning,
        BudgetLevel::Exceeded => BudgetLevelDto::Exceeded,
    }
}

/// Parses a save-budget input.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when an id or role name is invalid.
pub(crate) fn budget_input_in(input: BudgetInputDto) -> Result<BudgetInput, ApiError> {
    let id = match input.id {
        Some(id) => Some(parse_budget_id(&id)?),
        None => None,
    };
    Ok(BudgetInput {
        id,
        scope: budget_scope_in(input.scope)?,
        period: period_in(input.period),
        max_tokens: input.max_tokens,
    })
}

fn budget_scope_in(scope: BudgetScopeDto) -> Result<BudgetScope, ApiError> {
    Ok(match scope {
        BudgetScopeDto::AllProjects => BudgetScope::AllProjects,
        BudgetScopeDto::Project { project } => BudgetScope::Project(parse_project_id(&project)?),
        BudgetScopeDto::Role { project, role } => {
            BudgetScope::Role(parse_project_id(&project)?, role_name_in(role)?)
        }
        BudgetScopeDto::Task { task } => BudgetScope::Task(parse_task_id(&task)?),
    })
}

fn period_in(period: BudgetPeriodDto) -> BudgetPeriod {
    match period {
        BudgetPeriodDto::Day => BudgetPeriod::Day,
        BudgetPeriodDto::Week => BudgetPeriod::Week,
        BudgetPeriodDto::Month => BudgetPeriod::Month,
        BudgetPeriodDto::Total => BudgetPeriod::Total,
    }
}

/// Parses a wire budget id.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the string is not a UUID.
pub(crate) fn parse_budget_id(id: &kas_protocol::BudgetId) -> Result<BudgetId, ApiError> {
    id.as_str().parse().map_err(|_| ApiError {
        code: ErrorCode::BadRequest,
        message: format!("invalid budget id `{}`", id.as_str()),
    })
}

#[cfg(test)]
mod tests {
    use super::usage_summary;
    use kas_app::UsageSummary;
    use kas_app::ports::OutputBytes;

    #[test]
    fn usage_summary_maps_output_byte_totals() {
        let summary = UsageSummary {
            today: 1,
            this_week: 2,
            rows: Vec::new(),
            daily: Vec::new(),
            output: OutputBytes {
                raw_bytes: 1200,
                delivered_bytes: 200,
            },
        };
        let dto = usage_summary(&summary);
        assert_eq!(dto.output_raw_bytes, 1200);
        assert_eq!(dto.output_delivered_bytes, 200);
    }
}
