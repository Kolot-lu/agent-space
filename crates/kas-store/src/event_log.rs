//! SQLite [`EventLog`](kas_app::EventLog).

use crate::codec::{from_json, nanos_to_time, time_to_nanos, to_json};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, collect_rows};
use kas_app::{AppResult, EventLog};
use kas_domain::{AgentEvent, AgentEventKind, AgentId};
use rusqlite::params;
use time::OffsetDateTime;

/// SQLite-backed append-only per-agent event log.
#[derive(Clone)]
pub struct SqliteEventLog {
    db: Db,
}

impl SqliteEventLog {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl EventLog for SqliteEventLog {
    async fn append(
        &self,
        agent: AgentId,
        at: OffsetDateTime,
        kind: AgentEventKind,
    ) -> AppResult<AgentEvent> {
        blocking(&self.db, move |conn| {
            let tx = conn.transaction().map_err(StoreError::from)?;
            let last: i64 = tx
                .query_row(
                    "SELECT COALESCE(MAX(seq), 0) FROM agent_events WHERE agent_id = ?1",
                    params![agent.to_string()],
                    |row| row.get(0),
                )
                .map_err(StoreError::from)?;
            let seq = u64::try_from(last)
                .map_err(|err| StoreError::Internal(format!("invalid event seq: {err}")))?
                .saturating_add(1);
            let kind_json = to_json(&kind)?;
            let seq_i64 = i64::try_from(seq)
                .map_err(|err| StoreError::Internal(format!("event seq out of range: {err}")))?;
            tx.execute(
                "INSERT INTO agent_events (agent_id, seq, at_nanos, kind_json)
                 VALUES (?1, ?2, ?3, ?4)",
                params![agent.to_string(), seq_i64, time_to_nanos(at)?, kind_json],
            )
            .map_err(StoreError::from)?;
            tx.commit().map_err(StoreError::from)?;
            Ok(AgentEvent {
                agent_id: agent,
                seq,
                at,
                kind,
            })
        })
        .await
    }

    async fn tail(
        &self,
        agent: AgentId,
        after_seq: u64,
        limit: usize,
    ) -> AppResult<Vec<AgentEvent>> {
        let after_seq = i64::try_from(after_seq).unwrap_or(i64::MAX);
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        blocking(&self.db, move |conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT agent_id, seq, at_nanos, kind_json FROM agent_events
                     WHERE agent_id = ?1 AND seq > ?2
                     ORDER BY seq ASC
                     LIMIT ?3",
                )
                .map_err(StoreError::from)?;
            let rows = stmt
                .query_map(params![agent.to_string(), after_seq, limit], map_event)
                .map_err(StoreError::from)?;
            collect_rows(rows)
        })
        .await
    }

    async fn last_seq(&self, agent: AgentId) -> AppResult<Option<u64>> {
        blocking(&self.db, move |conn| {
            let seq: Option<i64> = conn
                .query_row(
                    "SELECT MAX(seq) FROM agent_events WHERE agent_id = ?1",
                    params![agent.to_string()],
                    |row| row.get(0),
                )
                .map_err(StoreError::from)?;
            match seq {
                None => Ok(None),
                Some(value) => Ok(Some(u64::try_from(value).map_err(|err| {
                    StoreError::Internal(format!("invalid event seq: {err}"))
                })?)),
            }
        })
        .await
    }
}

fn map_event(row: &rusqlite::Row<'_>) -> rusqlite::Result<AgentEvent> {
    let agent_text: String = row.get(0)?;
    let seq: i64 = row.get(1)?;
    let nanos: i64 = row.get(2)?;
    let kind_json: String = row.get(3)?;
    let agent_id = agent_text
        .parse::<AgentId>()
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    let seq =
        u64::try_from(seq).map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    let at = nanos_to_time(nanos)
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    let kind: AgentEventKind = from_json(&kind_json)
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    Ok(AgentEvent {
        agent_id,
        seq,
        at,
        kind,
    })
}
