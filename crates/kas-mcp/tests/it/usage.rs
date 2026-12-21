//! Coordinator `get_usage` text, with and without standing budgets.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::common::fixture::fixture;
use super::common::http::call_coord_tool;
use kas_app::{BudgetInput, ProjectScope};
use kas_domain::{BudgetPeriod, BudgetScope, RoleName};

#[tokio::test]
async fn get_usage_without_budgets_reports_totals() {
    let fx = fixture("kas-mcp-usage-wt").await;
    let text = call_coord_tool(&fx, "get_usage", "{}").await;
    assert!(text.contains("today:"), "{text}");
    assert!(text.contains("total:"), "{text}");
    assert!(text.contains("(no budgets)"), "{text}");
    assert!(!text.to_ascii_lowercase().contains("cost"), "{text}");
    assert!(!text.contains('$'), "{text}");
}

#[tokio::test]
async fn get_usage_includes_budget_status_line() {
    let fx = fixture("kas-mcp-usage-budgets-wt").await;
    let usage = fx.app.usage().expect("usage");
    usage
        .save_budget(
            ProjectScope::Owner,
            BudgetInput {
                id: None,
                scope: BudgetScope::Role(fx.project_id, RoleName::new("core").expect("role")),
                period: BudgetPeriod::Day,
                max_tokens: 100,
            },
        )
        .await
        .expect("budget");
    let text = call_coord_tool(&fx, "get_usage", r#"{"window":"today","group":"role"}"#).await;
    assert!(text.contains("budgets:"), "{text}");
    assert!(text.contains("role core"), "{text}");
    assert!(
        text.contains("ok") || text.contains("warning") || text.contains("exceeded"),
        "{text}"
    );
}
