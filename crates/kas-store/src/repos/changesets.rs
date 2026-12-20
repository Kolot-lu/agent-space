//! SQLite [`ChangesetRepo`](kas_app::ports::ChangesetRepo).

use crate::codec::{time_to_nanos, to_json};
use crate::db::Db;
use crate::repos::{
    blocking, decode_optional_payload, execute_unit, get_payload_by_id, query_payloads, sql_limit,
};
use kas_app::ports::ChangesetRepo;
use kas_app::{AppError, AppResult};
use kas_domain::{Changeset, ChangesetId, ProjectId};
use rusqlite::params;

/// SQLite-backed changeset store.
#[derive(Clone)]
pub struct SqliteChangesetRepo {
    db: Db,
}

impl SqliteChangesetRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl ChangesetRepo for SqliteChangesetRepo {
    async fn save(&self, changeset: &Changeset) -> AppResult<()> {
        let id = changeset.id().to_string();
        let project = changeset.project().to_string();
        let created_at = time_to_nanos(changeset.created_at()).map_err(AppError::from)?;
        let open = i64::from(changeset.open());
        let payload = to_json(changeset).map_err(AppError::from)?;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO changesets (id, project_id, created_at, open, payload)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET
                    project_id = excluded.project_id,
                    created_at = excluded.created_at,
                    open = excluded.open,
                    payload = excluded.payload",
                params![id, project, created_at, open, payload],
            )
        })
        .await
    }

    async fn get(&self, id: ChangesetId) -> AppResult<Option<Changeset>> {
        let key = id.to_string();
        blocking(&self.db, move |conn| {
            decode_optional_payload(get_payload_by_id(conn, "changesets", &key)?)
        })
        .await
    }

    async fn list_by_project(
        &self,
        project: ProjectId,
        open_only: bool,
        limit: u32,
    ) -> AppResult<Vec<Changeset>> {
        let project = project.to_string();
        let limit = sql_limit(usize::try_from(limit).unwrap_or(usize::MAX));
        let open_flag = i64::from(open_only);
        blocking(&self.db, move |conn| {
            query_payloads(
                conn,
                "SELECT payload FROM changesets
                 WHERE project_id = ?1 AND (?2 = 0 OR open = 1)
                 ORDER BY created_at DESC, id DESC
                 LIMIT ?3",
                params![project, open_flag, limit],
            )
        })
        .await
    }
}
