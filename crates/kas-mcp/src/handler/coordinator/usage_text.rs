//! Compact text for coordinator `get_usage`.

use kas_app::UsageSummary;
use kas_domain::{BudgetLevel, BudgetPeriod, BudgetScope, BudgetStatus, UsageGroup, UsageWindow};

/// Totals, top grouped rows and budget statuses as short text.
#[must_use]
pub(super) fn format_usage(
    summary: &UsageSummary,
    budgets: &[BudgetStatus],
    window: UsageWindow,
    group: UsageGroup,
) -> String {
    let total = window_total(summary);
    let mut lines = vec![
        format!("today: {}", summary.today),
        format!("this week: {}", summary.this_week),
        format!(
            "window: {} group: {}",
            window_name(window),
            group_name(group)
        ),
        format!("total: {total}"),
        "rows:".into(),
    ];
    for row in summary.rows.iter().take(8) {
        lines.push(format!(
            "{} {} {:.0}%",
            row.label(),
            row.tokens().total(),
            row.share_percent()
        ));
    }
    lines.push("budgets:".into());
    if budgets.is_empty() {
        lines.push("(no budgets)".into());
    } else {
        for status in budgets {
            lines.push(budget_line(status));
        }
    }
    lines.join("\n")
}

fn window_total(summary: &UsageSummary) -> u64 {
    summary
        .rows
        .iter()
        .map(|row| row.tokens().total())
        .fold(0_u64, u64::saturating_add)
}

fn budget_line(status: &BudgetStatus) -> String {
    format!(
        "{} {} {}/{} {} {:.0}%",
        scope_label(status.budget().scope()),
        period_label(status.budget().period()),
        status.used(),
        status.budget().max_tokens(),
        level_label(status.level()),
        status.percent()
    )
}

fn scope_label(scope: &BudgetScope) -> String {
    match scope {
        BudgetScope::AllProjects => "all projects".into(),
        BudgetScope::Project(_) => "project".into(),
        BudgetScope::Role(_, role) => format!("role {}", role.as_str()),
        BudgetScope::Task(_) => "task".into(),
    }
}

fn period_label(period: BudgetPeriod) -> &'static str {
    match period {
        BudgetPeriod::Day => "daily",
        BudgetPeriod::Week => "weekly",
        BudgetPeriod::Month => "monthly",
        BudgetPeriod::Total => "total",
    }
}

fn level_label(level: BudgetLevel) -> &'static str {
    match level {
        BudgetLevel::Ok => "ok",
        BudgetLevel::Warning => "warning",
        BudgetLevel::Exceeded => "exceeded",
    }
}

fn window_name(window: UsageWindow) -> &'static str {
    match window {
        UsageWindow::Today => "today",
        UsageWindow::Last7Days => "last_7_days",
        UsageWindow::ThisWeek => "this_week",
        UsageWindow::ThisMonth => "this_month",
        UsageWindow::All => "all",
    }
}

fn group_name(group: UsageGroup) -> &'static str {
    match group {
        UsageGroup::Project => "project",
        UsageGroup::Role => "role",
        UsageGroup::Agent => "agent",
        UsageGroup::Task => "task",
        UsageGroup::Model => "model",
    }
}
