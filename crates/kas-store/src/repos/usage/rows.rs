//! Decode and fold helpers for the SQLite usage ledger.

use crate::codec::{from_json, nanos_to_time, parse_id, time_to_nanos};
use crate::error::StoreError;
use crate::repos::query_mapped;
use kas_app::ports::{TaskModelTokens, UsageFilter};
use kas_app::{AppError, AppResult};
use kas_domain::{
    AgentId, BudgetScope, DailyTokens, ProjectId, ProviderId, RoleName, TaskId, TokenBudget,
    TokenUsage, UsageEntry, UsageGroup,
};
use rusqlite::{OptionalExtension, params};

pub(super) fn budget_project(
    conn: &rusqlite::Connection,
    budget: &TokenBudget,
) -> AppResult<Option<String>> {
    match budget.scope() {
        BudgetScope::AllProjects => Ok(None),
        BudgetScope::Project(project) | BudgetScope::Role(project, _) => {
            Ok(Some(project.to_string()))
        }
        BudgetScope::Task(task) => conn
            .query_row(
                "SELECT project_id FROM tasks WHERE id = ?1",
                params![task.to_string()],
                |row| row.get(0),
            )
            .optional()
            .map_err(StoreError::from)
            .map_err(AppError::from),
    }
}

pub(super) fn load_filter_rows(
    conn: &rusqlite::Connection,
    filter: &UsageFilter,
) -> AppResult<Vec<UsageEntry>> {
    let (sql, values) = filtered_sql(
        "SELECT at, project_id, agent_id, task_id, role, provider, model,
                input, output, cache_read, cache_write
         FROM usage_entries",
        "",
        filter,
    )?;
    query_mapped(conn, &sql, rusqlite::params_from_iter(values), map_entry)
}

fn map_entry(row: &rusqlite::Row<'_>) -> rusqlite::Result<UsageEntry> {
    decode_entry(row).map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))
}

fn decode_entry(row: &rusqlite::Row<'_>) -> AppResult<UsageEntry> {
    let at = nanos_to_time(row.get(0).map_err(StoreError::from)?).map_err(AppError::from)?;
    let project = parse_id::<ProjectId>(
        &row.get::<_, String>(1).map_err(StoreError::from)?,
        "project",
    )?;
    let agent = parse_id::<AgentId>(&row.get::<_, String>(2).map_err(StoreError::from)?, "agent")?;
    let task = match row.get::<_, Option<String>>(3).map_err(StoreError::from)? {
        Some(raw) => Some(parse_id::<TaskId>(&raw, "task")?),
        None => None,
    };
    let role = RoleName::new(row.get::<_, String>(4).map_err(StoreError::from)?)
        .map_err(|err| AppError::Storage(err.to_string()))?;
    let provider = ProviderId::new(row.get::<_, String>(5).map_err(StoreError::from)?)
        .map_err(|err| AppError::Storage(err.to_string()))?;
    let model: String = row.get(6).map_err(StoreError::from)?;
    let tokens = TokenUsage {
        input: u64_col(row, 7)?,
        output: u64_col(row, 8)?,
        cache_read: u64_col(row, 9)?,
        cache_write: u64_col(row, 10)?,
    };
    Ok(UsageEntry::new(
        at,
        project,
        agent,
        task,
        role,
        (provider, model),
        tokens,
    ))
}

fn u64_col(row: &rusqlite::Row<'_>, idx: usize) -> AppResult<u64> {
    let value: i64 = row.get(idx).map_err(StoreError::from)?;
    u64::try_from(value).map_err(|_| AppError::Storage(format!("token column {idx} out of range")))
}

pub(super) fn token_i64(value: u64) -> AppResult<i64> {
    i64::try_from(value).map_err(|_| AppError::Storage("token count overflow".into()))
}

pub(super) fn load_task_model_totals(
    conn: &rusqlite::Connection,
    filter: &UsageFilter,
) -> AppResult<Vec<TaskModelTokens>> {
    let (mut sql, values) = filtered_sql(
        "SELECT task_id, provider, model, role,
                SUM(input + output + cache_read + cache_write), MAX(at)
         FROM usage_entries",
        " AND task_id IS NOT NULL",
        filter,
    )?;
    sql.push_str(" GROUP BY task_id, provider, model, role");
    query_mapped(
        conn,
        &sql,
        rusqlite::params_from_iter(values),
        map_task_model,
    )
}

fn filtered_sql(
    select: &str,
    extra_where: &str,
    filter: &UsageFilter,
) -> AppResult<(String, Vec<rusqlite::types::Value>)> {
    let since = time_to_nanos(filter.since).map_err(AppError::from)?;
    let mut sql = String::from(select);
    sql.push_str(" WHERE at >= ?1");
    sql.push_str(extra_where);
    let mut values: Vec<rusqlite::types::Value> = vec![since.into()];
    if let Some(project) = filter.project {
        sql.push_str(" AND project_id = ?");
        sql.push_str(&(values.len() + 1).to_string());
        values.push(project.to_string().into());
    }
    if let Some(task) = filter.task {
        sql.push_str(" AND task_id = ?");
        sql.push_str(&(values.len() + 1).to_string());
        values.push(task.to_string().into());
    }
    if let Some(role) = &filter.role {
        sql.push_str(" AND role = ?");
        sql.push_str(&(values.len() + 1).to_string());
        values.push(role.as_str().to_owned().into());
    }
    Ok((sql, values))
}

fn map_task_model(row: &rusqlite::Row<'_>) -> rusqlite::Result<TaskModelTokens> {
    decode_task_model(row).map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))
}

fn decode_task_model(row: &rusqlite::Row<'_>) -> AppResult<TaskModelTokens> {
    let task = parse_id::<TaskId>(&row.get::<_, String>(0).map_err(StoreError::from)?, "task")?;
    let provider = ProviderId::new(row.get::<_, String>(1).map_err(StoreError::from)?)
        .map_err(|err| AppError::Storage(err.to_string()))?;
    let model: String = row.get(2).map_err(StoreError::from)?;
    let role = RoleName::new(row.get::<_, String>(3).map_err(StoreError::from)?)
        .map_err(|err| AppError::Storage(err.to_string()))?;
    let tokens = u64_col(row, 4)?;
    let last_at = nanos_to_time(row.get(5).map_err(StoreError::from)?).map_err(AppError::from)?;
    Ok(TaskModelTokens {
        task,
        provider,
        model,
        role,
        tokens,
        last_at,
    })
}

pub(super) fn fold_totals(rows: Vec<UsageEntry>, group: UsageGroup) -> Vec<(String, TokenUsage)> {
    let mut map = std::collections::BTreeMap::<String, TokenUsage>::new();
    for entry in rows {
        *map.entry(entry.group_key(group)).or_default() += entry.tokens();
    }
    map.into_iter().collect()
}

pub(super) fn fold_daily(rows: &[UsageEntry], filter: &UsageFilter, days: u16) -> Vec<DailyTokens> {
    DailyTokens::from_samples(
        rows.iter()
            .map(|entry| (entry.at(), entry.tokens().total())),
        filter.offset,
        days,
    )
}

pub(super) fn decode_budget(json: &str) -> AppResult<TokenBudget> {
    from_json(json).map_err(AppError::from)
}
