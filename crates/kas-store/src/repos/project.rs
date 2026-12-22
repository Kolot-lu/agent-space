//! SQLite [`ProjectRepo`](kas_app::ProjectRepo).

use super::project_map::{COLUMNS, icon_columns, isolation_column, map_project};
use crate::codec::{time_to_nanos, to_json};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, collect_rows, execute_unit};
use kas_app::{AppError, AppResult, ProjectRepo};
use kas_domain::{ForgeSettings, Project, ProjectId};
use rusqlite::{OptionalExtension, params};

/// SQLite-backed project repository.
#[derive(Clone)]
pub struct SqliteProjectRepo {
    db: Db,
}

impl SqliteProjectRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl ProjectRepo for SqliteProjectRepo {
    async fn get(&self, id: ProjectId) -> AppResult<Option<Project>> {
        blocking(&self.db, move |conn| {
            conn.query_row(
                &format!("SELECT {COLUMNS} FROM projects WHERE id = ?1"),
                params![id.to_string()],
                map_project,
            )
            .optional()
            .map_err(StoreError::from)
            .map_err(AppError::from)
        })
        .await
    }

    async fn list(&self) -> AppResult<Vec<Project>> {
        blocking(&self.db, move |conn| {
            let mut stmt = conn
                .prepare(&format!(
                    "SELECT {COLUMNS} FROM projects ORDER BY created_at_nanos ASC, id ASC"
                ))
                .map_err(StoreError::from)?;
            let rows = stmt.query_map([], map_project).map_err(StoreError::from)?;
            collect_rows(rows)
        })
        .await
    }

    async fn save(&self, project: &Project) -> AppResult<()> {
        let id = project.id().to_string();
        let name = project.name().as_str().to_owned();
        let created = time_to_nanos(project.created_at())?;
        let repos_json = to_json(&project.repos()).map_err(AppError::from)?;
        let root = project.root().to_string_lossy().into_owned();
        let description = project.description().map(|d| d.as_str().to_owned());
        let (icon_kind, icon_value, icon_color) = icon_columns(project.icon());
        let isolation = isolation_column(project.isolation());
        let coordinator_can_edit = i64::from(project.coordinator_can_edit_identity());
        let storage_path = project
            .storage_path()
            .map(|path| path.to_string_lossy().into_owned());
        let forge_json = forge_column(project)?;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO projects (
                    id, name, created_at_nanos, repos_json, root, description,
                    icon_kind, icon_value, icon_color, isolation,
                    coordinator_can_edit_identity, storage_path, forge_json
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                 ON CONFLICT(id) DO UPDATE SET
                   name = excluded.name,
                   created_at_nanos = excluded.created_at_nanos,
                   repos_json = excluded.repos_json,
                   root = excluded.root,
                   description = excluded.description,
                   icon_kind = excluded.icon_kind,
                   icon_value = excluded.icon_value,
                   icon_color = excluded.icon_color,
                   isolation = excluded.isolation,
                   coordinator_can_edit_identity = excluded.coordinator_can_edit_identity,
                   storage_path = excluded.storage_path,
                   forge_json = excluded.forge_json",
                params![
                    id,
                    name,
                    created,
                    repos_json,
                    root,
                    description,
                    icon_kind,
                    icon_value,
                    icon_color,
                    isolation,
                    coordinator_can_edit,
                    storage_path,
                    forge_json
                ],
            )
        })
        .await
    }

    async fn delete(&self, id: ProjectId) -> AppResult<()> {
        blocking(&self.db, move |conn| {
            let changed = conn
                .execute(
                    "DELETE FROM projects WHERE id = ?1",
                    params![id.to_string()],
                )
                .map_err(StoreError::from)?;
            if changed == 0 {
                return Err(AppError::NotFound {
                    entity: "project",
                    id: id.to_string(),
                });
            }
            Ok(())
        })
        .await
    }

    async fn delete_data(&self, id: ProjectId) -> AppResult<()> {
        let project_id = id.to_string();
        blocking(&self.db, move |conn| {
            let tx = conn.transaction().map_err(StoreError::from)?;
            let exists: bool = tx
                .query_row(
                    "SELECT 1 FROM projects WHERE id = ?1",
                    params![project_id.as_str()],
                    |_| Ok(true),
                )
                .optional()
                .map_err(StoreError::from)?
                .unwrap_or(false);
            if !exists {
                return Err(AppError::NotFound {
                    entity: "project",
                    id: project_id,
                });
            }
            delete_project_data(&tx, project_id.as_str())?;
            tx.commit().map_err(StoreError::from)?;
            Ok(())
        })
        .await
    }
}

/// Removes every row of a project and the project itself, inside the caller's transaction.
pub(crate) fn delete_project_data(conn: &rusqlite::Connection, project: &str) -> AppResult<()> {
    const STATEMENTS: &[&str] = &[
        "DELETE FROM agent_events WHERE agent_id IN (
            SELECT id FROM agents WHERE project_id = ?1
         )",
        "DELETE FROM permission_requests WHERE agent_id IN (
            SELECT id FROM agents WHERE project_id = ?1
         )",
        "DELETE FROM agents WHERE project_id = ?1",
        "DELETE FROM tasks WHERE project_id = ?1",
        "DELETE FROM messages WHERE project_id = ?1",
        "DELETE FROM memory_records WHERE project_id = ?1",
        "DELETE FROM code_files WHERE project_id = ?1",
        "DELETE FROM module_summaries WHERE project_id = ?1",
        "DELETE FROM search_chunks WHERE project_id = ?1",
        "DELETE FROM storage_marks WHERE project_id = ?1",
        "DELETE FROM reports WHERE project_id = ?1",
        "DELETE FROM feed_entries WHERE project_id = ?1",
        "DELETE FROM project_autonomy WHERE project_id = ?1",
        "DELETE FROM secret_uses WHERE project_id = ?1",
        "DELETE FROM secrets WHERE project_id = ?1",
        "DELETE FROM changesets WHERE project_id = ?1",
        "DELETE FROM onboarding_findings WHERE project_id = ?1",
        "DELETE FROM questions WHERE project_id = ?1",
        "DELETE FROM usage_entries WHERE project_id = ?1",
        "DELETE FROM token_budgets WHERE project_id = ?1",
        "DELETE FROM task_reviews WHERE project_id = ?1",
        "DELETE FROM projects WHERE id = ?1",
    ];
    crate::repos::memory::purge_project_vectors(conn, project)?;
    for sql in STATEMENTS {
        conn.execute(sql, params![project])
            .map_err(StoreError::from)?;
    }
    Ok(())
}

/// JSON of the forge settings; `None` while the project has no forge connection.
fn forge_column(project: &Project) -> AppResult<Option<String>> {
    let forge = project.forge();
    if *forge == ForgeSettings::default() {
        return Ok(None);
    }
    to_json(forge).map(Some).map_err(AppError::from)
}
