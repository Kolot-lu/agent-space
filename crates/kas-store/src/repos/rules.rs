//! SQLite [`RuleRepo`](kas_app::ports::RuleRepo).

use crate::codec::{
    enum_text, from_json, nanos_to_time, parse_enum, parse_id, time_to_nanos, to_json,
};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, column, execute_unit, query_mapped};
use kas_app::ports::{RuleBatchRow, RuleRepo};
use kas_app::{AppError, AppResult};
use kas_domain::{MemoryRecordId, ProjectId, RuleMeta, RuleScope, RuleSource, Sender};
use rusqlite::{OptionalExtension, params};
use time::OffsetDateTime;

/// SQLite-backed rule-metadata store.
#[derive(Clone)]
pub struct SqliteRuleRepo {
    db: Db,
}

impl SqliteRuleRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

struct StoredMeta {
    record_id: String,
    scope: String,
    source: String,
    reason: Option<String>,
    proposed_by: String,
    enforced_by: String,
    last_confirmed_at: Option<i64>,
    last_matched_at: Option<i64>,
}

#[async_trait::async_trait]
impl RuleRepo for SqliteRuleRepo {
    async fn save(&self, meta: &RuleMeta) -> AppResult<()> {
        let row = encode_meta(meta)?;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO rule_meta
                    (record_id, scope, source, reason, proposed_by, enforced_by,
                     last_confirmed_at, last_matched_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(record_id) DO UPDATE SET
                    scope = excluded.scope,
                    source = excluded.source,
                    reason = excluded.reason,
                    proposed_by = excluded.proposed_by,
                    enforced_by = excluded.enforced_by,
                    last_confirmed_at = excluded.last_confirmed_at,
                    last_matched_at = excluded.last_matched_at",
                params![
                    row.record_id,
                    row.scope,
                    row.source,
                    row.reason,
                    row.proposed_by,
                    row.enforced_by,
                    row.last_confirmed_at,
                    row.last_matched_at
                ],
            )
        })
        .await
    }

    async fn get(&self, record: MemoryRecordId) -> AppResult<Option<RuleMeta>> {
        let key = record.to_string();
        blocking(&self.db, move |conn| {
            let row = conn
                .query_row(
                    "SELECT record_id, scope, source, reason, proposed_by, enforced_by,
                            last_confirmed_at, last_matched_at
                     FROM rule_meta WHERE record_id = ?1",
                    params![key],
                    map_row,
                )
                .optional()
                .map_err(StoreError::from)?;
            row.map(decode_meta).transpose()
        })
        .await
    }

    async fn list(&self, project: ProjectId) -> AppResult<Vec<RuleMeta>> {
        let project_id = project.to_string();
        blocking(&self.db, move |conn| {
            query_mapped(
                conn,
                "SELECT rule_meta.record_id, rule_meta.scope, rule_meta.source, rule_meta.reason,
                        rule_meta.proposed_by, rule_meta.enforced_by, rule_meta.last_confirmed_at,
                        rule_meta.last_matched_at
                 FROM rule_meta
                 INNER JOIN memory_records ON memory_records.id = rule_meta.record_id
                 WHERE memory_records.project_id = ?1
                 ORDER BY rule_meta.record_id",
                params![project_id],
                map_row,
            )?
            .into_iter()
            .map(decode_meta)
            .collect()
        })
        .await
    }

    async fn save_batch(&self, rows: &[RuleBatchRow]) -> AppResult<()> {
        let rows = rows.to_vec();
        blocking(&self.db, move |conn| {
            let tx = conn.transaction().map_err(StoreError::from)?;
            for row in &rows {
                execute_unit(
                    &tx,
                    "INSERT OR REPLACE INTO rule_review_batches
                        (batch_id, record_id, project_id, approved, decided_at_nanos, undone)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        row.batch,
                        row.rule.to_string(),
                        row.project.to_string(),
                        row.approved,
                        time_to_nanos(row.at)?,
                        row.undone
                    ],
                )?;
            }
            tx.commit().map_err(StoreError::from)?;
            Ok(())
        })
        .await
    }

    async fn batch(&self, project: ProjectId, batch: &str) -> AppResult<Vec<RuleBatchRow>> {
        let (project_id, batch_id) = (project.to_string(), batch.to_owned());
        blocking(&self.db, move |conn| {
            query_mapped(
                conn,
                &format!(
                    "{BATCH_SELECT} WHERE project_id = ?1 AND batch_id = ?2 ORDER BY record_id"
                ),
                params![project_id, batch_id],
                map_batch_row,
            )?
            .into_iter()
            .map(decode_batch_row)
            .collect()
        })
        .await
    }

    async fn last_batch(&self, project: ProjectId) -> AppResult<Vec<RuleBatchRow>> {
        let project_id = project.to_string();
        blocking(&self.db, move |conn| {
            query_mapped(
                conn,
                &format!(
                    "{BATCH_SELECT} WHERE project_id = ?1 AND batch_id = (
                        SELECT batch_id FROM rule_review_batches WHERE project_id = ?1
                        ORDER BY decided_at_nanos DESC, rowid DESC LIMIT 1)
                     ORDER BY record_id"
                ),
                params![project_id],
                map_batch_row,
            )?
            .into_iter()
            .map(decode_batch_row)
            .collect()
        })
        .await
    }

    async fn mark_batch_undone(&self, batch: &str) -> AppResult<()> {
        let batch_id = batch.to_owned();
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "UPDATE rule_review_batches SET undone = 1 WHERE batch_id = ?1",
                params![batch_id],
            )
        })
        .await
    }
}

const BATCH_SELECT: &str = "SELECT batch_id, record_id, project_id, approved, decided_at_nanos,
        undone FROM rule_review_batches";

type StoredBatchRow = (String, String, String, bool, i64, bool);

fn map_batch_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredBatchRow> {
    Ok((
        column(row, 0)?,
        column(row, 1)?,
        column(row, 2)?,
        column(row, 3)?,
        column(row, 4)?,
        column(row, 5)?,
    ))
}

fn decode_batch_row(row: StoredBatchRow) -> AppResult<RuleBatchRow> {
    Ok(RuleBatchRow {
        batch: row.0,
        rule: parse_id::<MemoryRecordId>(&row.1, "rule record")?,
        project: parse_id::<ProjectId>(&row.2, "project")?,
        approved: row.3,
        at: nanos_to_time(row.4).map_err(AppError::from)?,
        undone: row.5,
    })
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredMeta> {
    Ok(StoredMeta {
        record_id: column(row, 0)?,
        scope: column(row, 1)?,
        source: column(row, 2)?,
        reason: column(row, 3)?,
        proposed_by: column(row, 4)?,
        enforced_by: column(row, 5)?,
        last_confirmed_at: column(row, 6)?,
        last_matched_at: column(row, 7)?,
    })
}

fn encode_meta(meta: &RuleMeta) -> AppResult<StoredMeta> {
    Ok(StoredMeta {
        record_id: meta.record().to_string(),
        scope: meta.scope().to_string(),
        source: enum_text(meta.source())?,
        reason: meta.reason().map(ToOwned::to_owned),
        proposed_by: to_json(meta.proposed_by())?,
        enforced_by: to_json(&meta.enforced_by().to_vec())?,
        last_confirmed_at: optional_nanos(meta.last_confirmed_at())?,
        last_matched_at: optional_nanos(meta.last_matched_at())?,
    })
}

fn decode_meta(row: StoredMeta) -> AppResult<RuleMeta> {
    let record = parse_id::<MemoryRecordId>(&row.record_id, "rule record")?;
    let scope = row
        .scope
        .parse::<RuleScope>()
        .map_err(|err| AppError::Storage(format!("invalid rule scope `{}`: {err}", row.scope)))?;
    RuleMeta::restore(
        record,
        scope,
        parse_enum::<RuleSource>(&row.source, "rule source")?,
        row.reason,
        from_json::<Sender>(&row.proposed_by)?,
        from_json(&row.enforced_by)?,
        optional_time(row.last_confirmed_at)?,
        optional_time(row.last_matched_at)?,
    )
    .map_err(|err| AppError::Storage(format!("rule meta `{}`: {err}", row.record_id)))
}

fn optional_nanos(at: Option<OffsetDateTime>) -> AppResult<Option<i64>> {
    at.map(time_to_nanos).transpose().map_err(AppError::from)
}

fn optional_time(nanos: Option<i64>) -> AppResult<Option<OffsetDateTime>> {
    nanos.map(nanos_to_time).transpose().map_err(AppError::from)
}
