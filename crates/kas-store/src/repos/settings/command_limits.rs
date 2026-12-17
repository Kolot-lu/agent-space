//! Persisted command admission / memory-guard limits.

use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, execute_unit};
use kas_app::{AppResult, CommandLimits, MemoryPolicy};
use rusqlite::{OptionalExtension, params};

/// Loads the single-row command limits, if any.
pub(super) async fn load(db: &Db) -> AppResult<Option<CommandLimits>> {
    blocking(db, move |conn| {
        let row = conn
            .query_row(
                "SELECT heavy_cap, min_ram_available_percent, max_cpu_percent,
                        act_ram_percent, memory_policy
                 FROM settings_command_limits WHERE id = 1",
                [],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, String>(4)?,
                    ))
                },
            )
            .optional()
            .map_err(StoreError::from)?;
        let Some((heavy_cap, min_ram, max_cpu, act_ram, policy)) = row else {
            return Ok(None);
        };
        let memory_policy = MemoryPolicy::parse(&policy)
            .ok_or_else(|| StoreError::Internal(format!("unknown memory_policy `{policy}`")))?;
        Ok(Some(CommandLimits {
            heavy_cap: u32::try_from(heavy_cap).map_err(|_| {
                StoreError::Internal(format!("heavy_cap out of range: {heavy_cap}"))
            })?,
            min_ram_available_percent: u8::try_from(min_ram).map_err(|_| {
                StoreError::Internal(format!("min_ram_available_percent out of range: {min_ram}"))
            })?,
            max_cpu_percent: u8::try_from(max_cpu).map_err(|_| {
                StoreError::Internal(format!("max_cpu_percent out of range: {max_cpu}"))
            })?,
            act_ram_percent: u8::try_from(act_ram).map_err(|_| {
                StoreError::Internal(format!("act_ram_percent out of range: {act_ram}"))
            })?,
            memory_policy,
        }))
    })
    .await
}

/// Upserts the single-row command limits.
pub(super) async fn save(db: &Db, limits: &CommandLimits) -> AppResult<()> {
    let heavy_cap = i64::from(limits.heavy_cap);
    let min_ram = i64::from(limits.min_ram_available_percent);
    let max_cpu = i64::from(limits.max_cpu_percent);
    let act_ram = i64::from(limits.act_ram_percent);
    let policy = limits.memory_policy.as_str().to_owned();
    blocking(db, move |conn| {
        execute_unit(
            conn,
            "INSERT INTO settings_command_limits (
                id, heavy_cap, min_ram_available_percent, max_cpu_percent,
                act_ram_percent, memory_policy
             ) VALUES (1, ?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
                heavy_cap = excluded.heavy_cap,
                min_ram_available_percent = excluded.min_ram_available_percent,
                max_cpu_percent = excluded.max_cpu_percent,
                act_ram_percent = excluded.act_ram_percent,
                memory_policy = excluded.memory_policy",
            params![heavy_cap, min_ram, max_cpu, act_ram, policy],
        )
    })
    .await
}
