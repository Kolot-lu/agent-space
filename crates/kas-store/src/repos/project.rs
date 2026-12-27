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
            delete_project_data(&tx, project_id.as_str(), ProjectDelete::Removal)?;
            tx.commit().map_err(StoreError::from)?;
            Ok(())
        })
        .await
    }
}

/// Tables with a `project_id` column that an archive Replace also clears. Children first.
const REPLACED_TABLES: &[&str] = &[
    "agents",
    "tasks",
    "messages",
    "memory_records",
    "code_files",
    "module_summaries",
    "search_chunks",
    "storage_marks",
    "reports",
    "feed_entries",
    "project_autonomy",
    "secret_uses",
    "secrets",
    "changesets",
    "onboarding_findings",
    "question_asks",
    "questions",
    "usage_entries",
    "token_budgets",
    "task_reviews",
];

/// Tables with a `project_id` column cleared only when the project is removed. An archive
/// Replace keeps them (settings, tooling and history merge with the archive rows).
const REMOVED_ONLY_TABLES: &[&str] = &[
    "rule_review_batches",
    "command_output_bytes",
    "command_journal",
    "command_history",
    "code_symbols",
    "project_identity_undo",
    "attachments",
    "uploads",
    "forge_links",
    "merge_entries",
    "mcp_servers",
    "skills",
    "plan_edges",
    "plan_nodes",
    "plan_phases",
    "settings_last_used",
    "settings_project",
    "settings_role",
];

/// Rows that belong to a project through a parent row; deleted before the parents.
const CHILD_STATEMENTS: &[&str] = &[
    "DELETE FROM agent_events WHERE agent_id IN (
        SELECT id FROM agents WHERE project_id = ?1
     )",
    "DELETE FROM permission_requests WHERE agent_id IN (
        SELECT id FROM agents WHERE project_id = ?1
     )",
];

/// Child rows cleared only on removal, before their parents.
const REMOVED_ONLY_CHILDREN: &[&str] = &[
    "DELETE FROM context_snapshots WHERE agent_id IN (
        SELECT id FROM agents WHERE project_id = ?1
     ) OR task_id IN (SELECT id FROM tasks WHERE project_id = ?1)",
    "DELETE FROM preview_screenshots WHERE agent_id IN (
        SELECT id FROM agents WHERE project_id = ?1
     )",
    "DELETE FROM task_skills WHERE task_id IN (
        SELECT id FROM tasks WHERE project_id = ?1
     )",
    "DELETE FROM rule_meta WHERE record_id IN (
        SELECT id FROM memory_records WHERE project_id = ?1
     )",
    "DELETE FROM budget_warnings WHERE budget_id IN (
        SELECT id FROM token_budgets WHERE project_id = ?1
     )",
];

/// How much of a project [`delete_project_data`] removes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProjectDelete {
    /// The project is removed: every row keyed by it goes, `vector_keys` with the vectors.
    Removal,
    /// An archive Replace: the rows the archive brings back; settings and tooling stay.
    ArchiveReplace,
}

/// Every table a removal clears by `project_id` (`vector_keys` goes with the vectors).
#[cfg(test)]
pub(crate) fn removed_tables() -> Vec<&'static str> {
    let mut all = REPLACED_TABLES.to_vec();
    all.extend_from_slice(REMOVED_ONLY_TABLES);
    all.push("vector_keys");
    all
}

/// Removes the rows of a project and the project itself, inside the caller's transaction.
pub(crate) fn delete_project_data(
    conn: &rusqlite::Connection,
    project: &str,
    scope: ProjectDelete,
) -> AppResult<()> {
    crate::repos::memory::purge_project_vectors(conn, project)?;
    let removal = scope == ProjectDelete::Removal;
    let children = CHILD_STATEMENTS
        .iter()
        .chain(REMOVED_ONLY_CHILDREN.iter().filter(|_| removal));
    for sql in children {
        conn.execute(sql, params![project])
            .map_err(StoreError::from)?;
    }
    let tables = REMOVED_ONLY_TABLES
        .iter()
        .filter(|_| removal)
        .chain(REPLACED_TABLES.iter());
    for table in tables {
        conn.execute(
            &format!("DELETE FROM {table} WHERE project_id = ?1"),
            params![project],
        )
        .map_err(StoreError::from)?;
    }
    conn.execute("DELETE FROM projects WHERE id = ?1", params![project])
        .map_err(StoreError::from)?;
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

#[cfg(test)]
#[path = "project_delete_tests.rs"]
mod delete_tests;
