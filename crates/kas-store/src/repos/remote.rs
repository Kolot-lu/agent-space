//! SQLite [`PairedClientRepo`] and [`RemoteAuditRepo`].

use crate::codec::{nanos_to_time, time_to_nanos};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, execute_unit, query_mapped};
use kas_app::ports::{PairedClientRepo, RemoteAuditRepo};
use kas_app::{AppError, AppResult};
use kas_domain::{
    AuditOutcome, ClientKey, DevicePermission, PairedClient, RemoteAuditEntry, RestorePairedClient,
};
use rusqlite::OptionalExtension;
use rusqlite::params;
use time::OffsetDateTime;

const CLIENT_COLS: &str = "client_key, name, permission, created_at, last_seen, revoked_at";

/// SQLite-backed paired-client store.
#[derive(Clone)]
pub struct SqlitePairedClientRepo {
    db: Db,
}

impl SqlitePairedClientRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

/// SQLite-backed audit store.
#[derive(Clone)]
pub struct SqliteRemoteAuditRepo {
    db: Db,
}

impl SqliteRemoteAuditRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

type ClientRow = (String, String, String, i64, Option<i64>, Option<i64>);

fn client_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ClientRow> {
    Ok((
        row.get("client_key")?,
        row.get("name")?,
        row.get("permission")?,
        row.get("created_at")?,
        row.get("last_seen")?,
        row.get("revoked_at")?,
    ))
}

fn optional_time(nanos: Option<i64>) -> AppResult<Option<OffsetDateTime>> {
    nanos
        .map(|value| nanos_to_time(value).map_err(AppError::from))
        .transpose()
}

fn decode_client(row: ClientRow) -> AppResult<PairedClient> {
    let (key, name, permission, created, seen, revoked) = row;
    Ok(PairedClient::restore(RestorePairedClient {
        key: ClientKey::from_b64(&key).map_err(AppError::from)?,
        name,
        permission: DevicePermission::from_name(&permission)
            .ok_or_else(|| AppError::Storage("invalid device permission".into()))?,
        created_at: nanos_to_time(created).map_err(AppError::from)?,
        last_seen: optional_time(seen)?,
        revoked_at: optional_time(revoked)?,
    }))
}

fn nanos_opt(at: Option<OffsetDateTime>) -> AppResult<Option<i64>> {
    at.map(|value| time_to_nanos(value).map_err(AppError::from))
        .transpose()
}

#[async_trait::async_trait]
impl PairedClientRepo for SqlitePairedClientRepo {
    async fn save(&self, client: &PairedClient) -> AppResult<()> {
        let key = client.key().to_b64();
        let name = client.name().to_owned();
        let permission = client.permission().name();
        let created = time_to_nanos(client.created_at()).map_err(AppError::from)?;
        let seen = nanos_opt(client.last_seen())?;
        let revoked = nanos_opt(client.revoked_at())?;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO paired_clients
                    (client_key, name, permission, created_at, last_seen, revoked_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(client_key) DO UPDATE SET
                    name = ?2, permission = ?3, created_at = ?4, last_seen = ?5, revoked_at = ?6",
                params![key, name, permission, created, seen, revoked],
            )
        })
        .await
    }

    async fn get(&self, key: &ClientKey) -> AppResult<Option<PairedClient>> {
        let key = key.to_b64();
        blocking(&self.db, move |conn| {
            let sql = format!("SELECT {CLIENT_COLS} FROM paired_clients WHERE client_key = ?1");
            let found = conn
                .query_row(&sql, params![key], client_row)
                .optional()
                .map_err(StoreError::from)?;
            found.map(decode_client).transpose()
        })
        .await
    }

    async fn list(&self) -> AppResult<Vec<PairedClient>> {
        blocking(&self.db, move |conn| {
            let sql = format!(
                "SELECT {CLIENT_COLS} FROM paired_clients ORDER BY created_at ASC, client_key ASC"
            );
            query_mapped(conn, &sql, [], client_row)?
                .into_iter()
                .map(decode_client)
                .collect()
        })
        .await
    }
}

type AuditRow = (String, String, String, i64, String);

fn audit_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<AuditRow> {
    Ok((
        row.get("client_key")?,
        row.get("client_name")?,
        row.get("command")?,
        row.get("at")?,
        row.get("outcome")?,
    ))
}

fn decode_audit(row: AuditRow) -> AppResult<RemoteAuditEntry> {
    let (key, name, command, at, outcome) = row;
    Ok(RemoteAuditEntry {
        client_key: ClientKey::from_b64(&key).map_err(AppError::from)?,
        client_name: name,
        command,
        at: nanos_to_time(at).map_err(AppError::from)?,
        outcome: AuditOutcome::from_name(&outcome)
            .ok_or_else(|| AppError::Storage("invalid audit outcome".into()))?,
    })
}

#[async_trait::async_trait]
impl RemoteAuditRepo for SqliteRemoteAuditRepo {
    async fn append(&self, entry: &RemoteAuditEntry) -> AppResult<()> {
        let key = entry.client_key.to_b64();
        let name = entry.client_name.clone();
        let command = entry.command.clone();
        let at = time_to_nanos(entry.at).map_err(AppError::from)?;
        let outcome = entry.outcome.name();
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO remote_audit (client_key, client_name, command, at, outcome)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![key, name, command, at, outcome],
            )
        })
        .await
    }

    async fn list(
        &self,
        limit: u32,
        client: Option<&ClientKey>,
    ) -> AppResult<Vec<RemoteAuditEntry>> {
        let client = client.map(ClientKey::to_b64);
        blocking(&self.db, move |conn| {
            let sql = "SELECT client_key, client_name, command, at, outcome FROM remote_audit
                       WHERE (?1 IS NULL OR client_key = ?1)
                       ORDER BY at DESC, id DESC LIMIT ?2";
            query_mapped(conn, sql, params![client, i64::from(limit)], audit_row)?
                .into_iter()
                .map(decode_audit)
                .collect()
        })
        .await
    }

    async fn prune_before(&self, cutoff: OffsetDateTime) -> AppResult<u32> {
        let cutoff = time_to_nanos(cutoff).map_err(AppError::from)?;
        blocking(&self.db, move |conn| {
            let removed = conn
                .execute("DELETE FROM remote_audit WHERE at < ?1", params![cutoff])
                .map_err(StoreError::from)?;
            Ok(u32::try_from(removed).unwrap_or(u32::MAX))
        })
        .await
    }
}
