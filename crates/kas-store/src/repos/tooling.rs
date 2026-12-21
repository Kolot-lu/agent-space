//! SQLite [`ToolingRepo`](kas_app::ports::ToolingRepo).

use crate::codec::to_json;
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{
    blocking, decode_optional_payload, execute_unit, get_payload_by_id, query_mapped,
    query_payloads,
};
use kas_app::ports::ToolingRepo;
use kas_app::{AppError, AppResult};
use kas_domain::{McpServerConfig, McpServerId, ProjectId, Skill, SkillId, TaskId};
use rusqlite::{OptionalExtension, params};

/// SQLite-backed MCP server and skill store.
#[derive(Clone)]
pub struct SqliteToolingRepo {
    db: Db,
}

impl SqliteToolingRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

fn already(entity: &'static str, name: &str) -> AppError {
    AppError::AlreadyExists {
        entity,
        id: name.to_owned(),
    }
}

fn conflict_id(
    conn: &rusqlite::Connection,
    sql: &str,
    params: impl rusqlite::Params,
) -> AppResult<Option<String>> {
    conn.query_row(sql, params, |row| row.get(0))
        .optional()
        .map_err(StoreError::from)
        .map_err(AppError::from)
}

fn delete_row(conn: &rusqlite::Connection, sql: &str, id: &str) -> AppResult<()> {
    execute_unit(conn, sql, params![id])
}

fn upsert_named(
    conn: &rusqlite::Connection,
    table: &str,
    id: &str,
    project: Option<&str>,
    name: &str,
    payload: &str,
) -> AppResult<()> {
    let sql = format!(
        "INSERT INTO {table} (id, project_id, name, payload)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(id) DO UPDATE SET
            project_id = excluded.project_id,
            name = excluded.name,
            payload = excluded.payload"
    );
    execute_unit(conn, &sql, params![id, project, name, payload])
}

#[async_trait::async_trait]
impl ToolingRepo for SqliteToolingRepo {
    async fn list_servers(&self, project: ProjectId) -> AppResult<Vec<McpServerConfig>> {
        let project = project.to_string();
        blocking(&self.db, move |conn| {
            query_payloads(
                conn,
                "SELECT payload FROM mcp_servers WHERE project_id = ?1 ORDER BY name, id",
                params![project],
            )
        })
        .await
    }

    async fn get_server(&self, id: McpServerId) -> AppResult<Option<McpServerConfig>> {
        let key = id.to_string();
        blocking(&self.db, move |conn| {
            decode_optional_payload(get_payload_by_id(conn, "mcp_servers", &key)?)
        })
        .await
    }

    async fn save_server(&self, server: &McpServerConfig) -> AppResult<()> {
        let id = server.id().to_string();
        let project = server.project().to_string();
        let name = server.name().as_str().to_owned();
        let payload = to_json(server).map_err(AppError::from)?;
        blocking(&self.db, move |conn| {
            if conflict_id(
                conn,
                "SELECT id FROM mcp_servers WHERE project_id = ?1 AND name = ?2 AND id != ?3",
                params![project, name, id],
            )?
            .is_some()
            {
                return Err(already("mcp server", &name));
            }
            upsert_named(
                conn,
                "mcp_servers",
                &id,
                Some(project.as_str()),
                &name,
                &payload,
            )
        })
        .await
    }

    async fn delete_server(&self, id: McpServerId) -> AppResult<()> {
        let key = id.to_string();
        blocking(&self.db, move |conn| {
            delete_row(conn, "DELETE FROM mcp_servers WHERE id = ?1", &key)
        })
        .await
    }

    async fn list_skills(&self, project: Option<ProjectId>) -> AppResult<Vec<Skill>> {
        blocking(&self.db, move |conn| match project {
            None => query_payloads(
                conn,
                "SELECT payload FROM skills WHERE project_id IS NULL ORDER BY name, id",
                [],
            ),
            Some(project) => query_payloads(
                conn,
                "SELECT payload FROM skills WHERE project_id = ?1 ORDER BY name, id",
                params![project.to_string()],
            ),
        })
        .await
    }

    async fn get_skill(&self, id: SkillId) -> AppResult<Option<Skill>> {
        let key = id.to_string();
        blocking(&self.db, move |conn| {
            decode_optional_payload(get_payload_by_id(conn, "skills", &key)?)
        })
        .await
    }

    async fn save_skill(&self, skill: &Skill) -> AppResult<()> {
        let id = skill.id().to_string();
        let project = skill.project().map(|id| id.to_string());
        let name = skill.name().as_str().to_owned();
        let payload = to_json(skill).map_err(AppError::from)?;
        blocking(&self.db, move |conn| {
            let taken = match project.as_deref() {
                None => conflict_id(
                    conn,
                    "SELECT id FROM skills WHERE project_id IS NULL AND name = ?1 AND id != ?2",
                    params![name, id],
                )?,
                Some(project) => conflict_id(
                    conn,
                    "SELECT id FROM skills WHERE project_id = ?1 AND name = ?2 AND id != ?3",
                    params![project, name, id],
                )?,
            };
            if taken.is_some() {
                return Err(already("skill", &name));
            }
            upsert_named(conn, "skills", &id, project.as_deref(), &name, &payload)
        })
        .await
    }

    async fn delete_skill(&self, id: SkillId) -> AppResult<()> {
        let key = id.to_string();
        blocking(&self.db, move |conn| {
            delete_row(conn, "DELETE FROM skills WHERE id = ?1", &key)
        })
        .await
    }

    async fn task_skills(&self, task: TaskId) -> AppResult<Vec<SkillId>> {
        let key = task.to_string();
        blocking(&self.db, move |conn| {
            let raw: Vec<String> = query_mapped(
                conn,
                "SELECT skill_id FROM task_skills WHERE task_id = ?1 ORDER BY position, skill_id",
                params![key],
                |row| row.get(0),
            )?;
            raw.into_iter()
                .map(|id| {
                    id.parse::<SkillId>()
                        .map_err(|err| AppError::Storage(err.to_string()))
                })
                .collect()
        })
        .await
    }

    async fn set_task_skills(&self, task: TaskId, skills: Vec<SkillId>) -> AppResult<()> {
        let key = task.to_string();
        let ids: Vec<String> = skills.into_iter().map(|id| id.to_string()).collect();
        blocking(&self.db, move |conn| {
            let tx = conn.transaction().map_err(StoreError::from)?;
            execute_unit(
                &tx,
                "DELETE FROM task_skills WHERE task_id = ?1",
                params![key],
            )?;
            for (position, skill) in ids.iter().enumerate() {
                let pos = i64::try_from(position).unwrap_or(i64::MAX);
                execute_unit(
                    &tx,
                    "INSERT INTO task_skills (task_id, skill_id, position) VALUES (?1, ?2, ?3)",
                    params![key, skill, pos],
                )?;
            }
            tx.commit().map_err(StoreError::from)?;
            Ok(())
        })
        .await
    }
}
