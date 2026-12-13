//! SQLite [`PermissionRepo`](kas_app::PermissionRepo).

use crate::codec::{time_to_nanos, to_json};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, decode_optional_payload, get_payload_by_id, query_payloads};
use kas_app::{AppError, AppResult, PermissionRepo};
use kas_domain::{AgentId, PermissionRequest, PermissionRequestId, PermissionStatus};
use rusqlite::{params, params_from_iter};

/// SQLite-backed permission request repository.
#[derive(Clone)]
pub struct SqlitePermissionRepo {
    db: Db,
}

impl SqlitePermissionRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl PermissionRepo for SqlitePermissionRepo {
    async fn get(&self, id: PermissionRequestId) -> AppResult<Option<PermissionRequest>> {
        blocking(&self.db, move |conn| {
            let payload = get_payload_by_id(conn, "permission_requests", &id.to_string())?;
            decode_optional_payload(payload)
        })
        .await
    }

    async fn save(&self, request: &PermissionRequest) -> AppResult<()> {
        let request = request.clone();
        blocking(&self.db, move |conn| {
            let is_pending = i64::from(matches!(request.status(), PermissionStatus::Pending));
            let payload = to_json(&request)?;
            conn.execute(
                "INSERT INTO permission_requests (
                    id, agent_id, created_at_nanos, is_pending, payload
                 ) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET
                   agent_id = excluded.agent_id,
                   created_at_nanos = excluded.created_at_nanos,
                   is_pending = excluded.is_pending,
                   payload = excluded.payload",
                params![
                    request.id().to_string(),
                    request.agent_id().to_string(),
                    time_to_nanos(request.created_at())?,
                    is_pending,
                    payload
                ],
            )
            .map(|_| ())
            .map_err(StoreError::from)
            .map_err(AppError::from)
        })
        .await
    }

    async fn list_pending(&self, agents: &[AgentId]) -> AppResult<Vec<PermissionRequest>> {
        let agents: Vec<String> = agents.iter().map(ToString::to_string).collect();
        blocking(&self.db, move |conn| {
            if agents.is_empty() {
                return Ok(Vec::new());
            }
            let placeholders = (1..=agents.len())
                .map(|index| format!("?{index}"))
                .collect::<Vec<_>>()
                .join(", ");
            let sql = format!(
                "SELECT payload FROM permission_requests
                 WHERE is_pending = 1 AND agent_id IN ({placeholders})
                 ORDER BY created_at_nanos ASC, id ASC"
            );
            query_payloads(conn, &sql, params_from_iter(agents.iter()))
        })
        .await
    }
}
