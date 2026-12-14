//! SQLite [`ProjectIdentityUndoRepo`](kas_app::ProjectIdentityUndoRepo).

use crate::codec::{from_json, to_json};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, execute_unit};
use kas_app::{AppError, AppResult, ProjectIdentityUndoRepo};
use kas_domain::ProjectId;
use kas_domain::ProjectIdentity;
use rusqlite::{OptionalExtension, params};

/// SQLite-backed one-step identity undo store.
#[derive(Clone)]
pub struct SqliteIdentityUndoRepo {
    db: Db,
}

impl SqliteIdentityUndoRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl ProjectIdentityUndoRepo for SqliteIdentityUndoRepo {
    async fn save(&self, project: ProjectId, previous: &ProjectIdentity) -> AppResult<()> {
        let id = project.to_string();
        let identity = to_json(previous).map_err(AppError::from)?;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO project_identity_undo (project_id, identity)
                 VALUES (?1, ?2)
                 ON CONFLICT(project_id) DO UPDATE SET identity = excluded.identity",
                params![id, identity],
            )
        })
        .await
    }

    async fn take(&self, project: ProjectId) -> AppResult<Option<ProjectIdentity>> {
        let id = project.to_string();
        blocking(&self.db, move |conn| {
            let tx = conn.transaction().map_err(StoreError::from)?;
            let json: Option<String> = tx
                .query_row(
                    "SELECT identity FROM project_identity_undo WHERE project_id = ?1",
                    params![id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(StoreError::from)?;
            let Some(json) = json else {
                return Ok(None);
            };
            tx.execute(
                "DELETE FROM project_identity_undo WHERE project_id = ?1",
                params![id],
            )
            .map_err(StoreError::from)?;
            tx.commit().map_err(StoreError::from)?;
            from_json(&json).map(Some).map_err(AppError::from)
        })
        .await
    }

    async fn clear(&self, project: ProjectId) -> AppResult<()> {
        let id = project.to_string();
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "DELETE FROM project_identity_undo WHERE project_id = ?1",
                params![id],
            )
        })
        .await
    }
}
