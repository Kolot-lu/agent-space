//! SQLite [`UsageRepo`](kas_app::ports::UsageRepo).

mod rows;

use crate::codec::{enum_text, parse_enum, time_to_nanos, to_json};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, execute_unit, query_mapped};
use kas_app::ports::{TaskModelTokens, UsageFilter, UsageRepo};
use kas_app::{AppError, AppResult};
use kas_domain::{
    BudgetId, BudgetLevel, DailyTokens, ProjectId, TokenBudget, TokenUsage, UsageEntry, UsageGroup,
};
use rows::{
    budget_project, decode_budget, fold_daily, fold_totals, load_filter_rows,
    load_task_model_totals, token_i64,
};
use rusqlite::{OptionalExtension, params};
use time::OffsetDateTime;

/// SQLite-backed usage ledger and budgets.
#[derive(Clone)]
pub struct SqliteUsageRepo {
    db: Db,
}

impl SqliteUsageRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl UsageRepo for SqliteUsageRepo {
    async fn append(&self, entry: &UsageEntry) -> AppResult<()> {
        let entry = entry.clone();
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO usage_entries (
                    at, project_id, agent_id, task_id, role, provider, model,
                    input, output, cache_read, cache_write
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    time_to_nanos(entry.at()).map_err(AppError::from)?,
                    entry.project().to_string(),
                    entry.agent().to_string(),
                    entry.task().map(|id| id.to_string()),
                    entry.role().as_str(),
                    entry.provider().as_str(),
                    entry.model(),
                    token_i64(entry.tokens().input)?,
                    token_i64(entry.tokens().output)?,
                    token_i64(entry.tokens().cache_read)?,
                    token_i64(entry.tokens().cache_write)?,
                ],
            )
        })
        .await
    }

    async fn has_entries(&self, project: ProjectId) -> AppResult<bool> {
        let project = project.to_string();
        blocking(&self.db, move |conn| {
            let found: Option<i64> = conn
                .query_row(
                    "SELECT 1 FROM usage_entries WHERE project_id = ?1 LIMIT 1",
                    params![project],
                    |row| row.get(0),
                )
                .optional()
                .map_err(StoreError::from)?;
            Ok(found.is_some())
        })
        .await
    }

    async fn totals(
        &self,
        filter: UsageFilter,
        group: UsageGroup,
    ) -> AppResult<Vec<(String, TokenUsage)>> {
        blocking(&self.db, move |conn| {
            let rows = load_filter_rows(conn, &filter)?;
            Ok(fold_totals(rows, group))
        })
        .await
    }

    async fn daily(&self, filter: UsageFilter, days: u16) -> AppResult<Vec<DailyTokens>> {
        blocking(&self.db, move |conn| {
            let rows = load_filter_rows(conn, &filter)?;
            Ok(fold_daily(&rows, &filter, days))
        })
        .await
    }

    async fn sum(&self, filter: UsageFilter) -> AppResult<u64> {
        blocking(&self.db, move |conn| {
            let rows = load_filter_rows(conn, &filter)?;
            Ok(rows
                .iter()
                .map(|entry| entry.tokens().total())
                .fold(0_u64, u64::saturating_add))
        })
        .await
    }

    async fn task_model_totals(&self, filter: UsageFilter) -> AppResult<Vec<TaskModelTokens>> {
        blocking(&self.db, move |conn| load_task_model_totals(conn, &filter)).await
    }

    async fn list_budgets(&self, project: Option<ProjectId>) -> AppResult<Vec<TokenBudget>> {
        blocking(&self.db, move |conn| {
            let payloads: Vec<String> = match project {
                None => query_mapped(
                    conn,
                    "SELECT payload FROM token_budgets ORDER BY id",
                    [],
                    |row| row.get(0),
                )?,
                Some(project) => query_mapped(
                    conn,
                    "SELECT payload FROM token_budgets
                     WHERE project_id IS NULL OR project_id = ?1
                     ORDER BY id",
                    params![project.to_string()],
                    |row| row.get(0),
                )?,
            };
            payloads.iter().map(|json| decode_budget(json)).collect()
        })
        .await
    }

    async fn get_budget(&self, id: BudgetId) -> AppResult<Option<TokenBudget>> {
        let id = id.to_string();
        blocking(&self.db, move |conn| {
            let payload: Option<String> = conn
                .query_row(
                    "SELECT payload FROM token_budgets WHERE id = ?1",
                    params![id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(StoreError::from)?;
            payload.as_deref().map(decode_budget).transpose()
        })
        .await
    }

    async fn save_budget(&self, budget: &TokenBudget) -> AppResult<()> {
        let budget = budget.clone();
        blocking(&self.db, move |conn| {
            let project = budget_project(conn, &budget)?;
            let payload = to_json(&budget).map_err(AppError::from)?;
            execute_unit(
                conn,
                "INSERT INTO token_budgets (id, project_id, payload)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(id) DO UPDATE SET
                    project_id = excluded.project_id,
                    payload = excluded.payload",
                params![budget.id().to_string(), project, payload],
            )
        })
        .await
    }

    async fn delete_budget(&self, id: BudgetId) -> AppResult<()> {
        let id = id.to_string();
        blocking(&self.db, move |conn| {
            execute_unit(conn, "DELETE FROM token_budgets WHERE id = ?1", params![id])
        })
        .await
    }

    async fn warned(
        &self,
        budget: BudgetId,
        period_start: OffsetDateTime,
    ) -> AppResult<Option<BudgetLevel>> {
        let id = budget.to_string();
        let start = time_to_nanos(period_start).map_err(AppError::from)?;
        blocking(&self.db, move |conn| {
            let level: Option<String> = conn
                .query_row(
                    "SELECT level FROM budget_warnings WHERE budget_id = ?1 AND period_start = ?2",
                    params![id, start],
                    |row| row.get(0),
                )
                .optional()
                .map_err(StoreError::from)?;
            level
                .map(|raw| parse_enum(&raw, "budget_warnings.level"))
                .transpose()
        })
        .await
    }

    async fn set_warned(
        &self,
        budget: BudgetId,
        period_start: OffsetDateTime,
        level: BudgetLevel,
    ) -> AppResult<()> {
        let id = budget.to_string();
        let start = time_to_nanos(period_start).map_err(AppError::from)?;
        let text = enum_text(level)?;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO budget_warnings (budget_id, period_start, level)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(budget_id, period_start) DO UPDATE SET level = excluded.level",
                params![id, start, text],
            )
        })
        .await
    }
}
