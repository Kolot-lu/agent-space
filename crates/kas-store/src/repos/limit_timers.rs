//! SQLite [`LimitTimerRepo`](kas_app::LimitTimerRepo).

use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, collect_rows, execute_unit};
use kas_app::{AppError, AppResult, LimitState, LimitTimerRepo};
use kas_domain::{AgentId, LimitKind, ProviderId};
use rusqlite::{OptionalExtension, params};
use time::OffsetDateTime;

/// SQLite-backed provider limit timer store.
#[derive(Clone)]
pub struct SqliteLimitTimerRepo {
    db: Db,
}

impl SqliteLimitTimerRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl LimitTimerRepo for SqliteLimitTimerRepo {
    async fn list(&self) -> AppResult<Vec<LimitState>> {
        blocking(&self.db, |conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT provider, kind, resets_at, next_check_at, attempt, agents
                     FROM limit_timers
                     ORDER BY provider",
                )
                .map_err(StoreError::from)?;
            let rows = stmt.query_map([], read_raw_row).map_err(StoreError::from)?;
            let raw = collect_rows(rows)?;
            raw.into_iter().map(decode_row).collect()
        })
        .await
    }

    async fn get(&self, provider: &ProviderId) -> AppResult<Option<LimitState>> {
        let key = provider.to_string();
        blocking(&self.db, move |conn| {
            let row = conn
                .query_row(
                    "SELECT provider, kind, resets_at, next_check_at, attempt, agents
                     FROM limit_timers WHERE provider = ?1",
                    params![key],
                    read_raw_row,
                )
                .optional()
                .map_err(StoreError::from)?;
            match row {
                None => Ok(None),
                Some(raw) => decode_row(raw).map(Some),
            }
        })
        .await
    }

    async fn save(&self, state: &LimitState) -> AppResult<()> {
        let provider = state.provider.to_string();
        let kind = kind_name(state.kind).to_owned();
        let resets_at = state.resets_at.map(format_time);
        let next_check_at = format_time(state.next_check_at);
        let attempt = i64::from(state.attempt);
        let agents = encode_agents(&state.agents)?;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO limit_timers
                    (provider, kind, resets_at, next_check_at, attempt, agents)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(provider) DO UPDATE SET
                    kind = excluded.kind,
                    resets_at = excluded.resets_at,
                    next_check_at = excluded.next_check_at,
                    attempt = excluded.attempt,
                    agents = excluded.agents",
                params![provider, kind, resets_at, next_check_at, attempt, agents],
            )
        })
        .await
    }

    async fn delete(&self, provider: &ProviderId) -> AppResult<()> {
        let key = provider.to_string();
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "DELETE FROM limit_timers WHERE provider = ?1",
                params![key],
            )
        })
        .await
    }
}

type RawRow = (String, String, Option<String>, String, i64, String);

fn read_raw_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RawRow> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
    ))
}

fn decode_row(
    (provider, kind, resets_at, next_check_at, attempt, agents): RawRow,
) -> AppResult<LimitState> {
    let provider = ProviderId::new(provider).map_err(AppError::from)?;
    let kind = parse_kind(&kind)?;
    let resets_at = match resets_at {
        None => None,
        Some(raw) => Some(parse_time(&raw)?),
    };
    let next_check_at = parse_time(&next_check_at)?;
    let attempt = u32::try_from(attempt)
        .map_err(|_| AppError::Storage(format!("invalid limit timer attempt {attempt}")))?;
    let agents = decode_agents(&agents)?;
    Ok(LimitState {
        provider,
        kind,
        resets_at,
        next_check_at,
        attempt,
        agents,
    })
}

fn kind_name(kind: LimitKind) -> &'static str {
    kind.name()
}

fn parse_kind(raw: &str) -> AppResult<LimitKind> {
    match raw {
        "window_5h" => Ok(LimitKind::Window5h),
        "weekly" => Ok(LimitKind::Weekly),
        "rate_limit" => Ok(LimitKind::RateLimit),
        "unknown" => Ok(LimitKind::Unknown),
        other => Err(AppError::Storage(format!("unknown limit kind `{other}`"))),
    }
}

fn format_time(at: OffsetDateTime) -> String {
    at.unix_timestamp_nanos().to_string()
}

fn parse_time(raw: &str) -> AppResult<OffsetDateTime> {
    let nanos: i128 = raw.parse().map_err(|err| {
        AppError::Storage(format!("invalid limit timer timestamp `{raw}`: {err}"))
    })?;
    OffsetDateTime::from_unix_timestamp_nanos(nanos)
        .map_err(|err| AppError::Storage(format!("invalid limit timer nanos: {err}")))
}

fn encode_agents(agents: &[AgentId]) -> AppResult<String> {
    let ids: Vec<String> = agents.iter().map(ToString::to_string).collect();
    serde_json::to_string(&ids).map_err(|err| AppError::Storage(err.to_string()))
}

fn decode_agents(raw: &str) -> AppResult<Vec<AgentId>> {
    let ids: Vec<String> =
        serde_json::from_str(raw).map_err(|err| AppError::Storage(err.to_string()))?;
    ids.into_iter()
        .map(|id| id.parse::<AgentId>().map_err(AppError::from))
        .collect()
}
