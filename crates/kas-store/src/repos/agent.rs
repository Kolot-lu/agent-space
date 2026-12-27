//! SQLite [`AgentRepo`](kas_app::AgentRepo).

use crate::codec::to_json;
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{
    blocking, decode_optional_payload, delete_by_id, execute_unit, get_payload_by_id,
    query_payloads,
};
use kas_app::{AgentRepo, AppError, AppResult};
use kas_domain::{Agent, AgentId, AgentName, AgentWorkspace, ProjectId};
use rusqlite::{OptionalExtension, params};

/// SQLite-backed agent repository.
#[derive(Clone)]
pub struct SqliteAgentRepo {
    db: Db,
}

impl SqliteAgentRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl AgentRepo for SqliteAgentRepo {
    async fn get(&self, id: AgentId) -> AppResult<Option<Agent>> {
        blocking(&self.db, move |conn| {
            let payload = get_payload_by_id(conn, "agents", &id.to_string())?;
            decode_optional_payload(payload)
        })
        .await
    }

    async fn list_by_project(&self, project: ProjectId) -> AppResult<Vec<Agent>> {
        blocking(&self.db, move |conn| {
            query_payloads(
                conn,
                "SELECT payload FROM agents WHERE project_id = ?1
                 AND json_extract(payload, '$.removed_at') IS NULL ORDER BY name ASC",
                params![project.to_string()],
            )
        })
        .await
    }

    async fn list_all_by_project(&self, project: ProjectId) -> AppResult<Vec<Agent>> {
        blocking(&self.db, move |conn| {
            query_payloads(
                conn,
                "SELECT payload FROM agents WHERE project_id = ?1 ORDER BY name ASC",
                params![project.to_string()],
            )
        })
        .await
    }

    async fn find_by_name(&self, project: ProjectId, name: &AgentName) -> AppResult<Option<Agent>> {
        let name = name.as_str().to_owned();
        blocking(&self.db, move |conn| {
            let payload: Option<String> = conn
                .query_row(
                    "SELECT payload FROM agents WHERE project_id = ?1 AND name = ?2",
                    params![project.to_string(), name],
                    |row| row.get(0),
                )
                .optional()
                .map_err(StoreError::from)?;
            decode_optional_payload(payload)
        })
        .await
    }

    async fn save(&self, agent: &Agent) -> AppResult<()> {
        let agent = agent.clone();
        blocking(&self.db, move |conn| {
            let name_key = name_key(&agent);
            let conflict: Option<String> = conn
                .query_row(
                    "SELECT id FROM agents
                     WHERE project_id = ?1 AND name = ?2 AND id != ?3",
                    params![
                        agent.project_id().to_string(),
                        name_key,
                        agent.id().to_string()
                    ],
                    |row| row.get(0),
                )
                .optional()
                .map_err(StoreError::from)?;
            if let Some(existing_id) = conflict {
                return Err(AppError::AlreadyExists {
                    entity: "agent",
                    id: existing_id,
                });
            }
            let payload = to_json(&agent)?;
            let workspace_kind = workspace_kind_column(agent.workspace());
            execute_unit(
                conn,
                "INSERT INTO agents (id, project_id, name, payload, workspace_kind)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET
                   project_id = excluded.project_id,
                   name = excluded.name,
                   payload = excluded.payload,
                   workspace_kind = excluded.workspace_kind",
                params![
                    agent.id().to_string(),
                    agent.project_id().to_string(),
                    name_key,
                    payload,
                    workspace_kind
                ],
            )
        })
        .await
    }

    async fn delete(&self, id: AgentId) -> AppResult<()> {
        blocking(&self.db, move |conn| {
            delete_by_id(conn, "agents", "agent", &id.to_string())
        })
        .await
    }
}

/// Value of the `name` column, which only keeps names unique within a project. A removed agent
/// gets a key no agent can have (`#` is not allowed in names), so its name is free again. The
/// payload keeps the real name.
fn name_key(agent: &Agent) -> String {
    if agent.is_removed() {
        format!("{}#{}", agent.name().as_str(), agent.id())
    } else {
        agent.name().as_str().to_owned()
    }
}

fn workspace_kind_column(workspace: Option<&AgentWorkspace>) -> Option<&'static str> {
    match workspace {
        Some(AgentWorkspace::InPlace { .. }) => Some("in_place"),
        Some(AgentWorkspace::Worktree { .. }) => Some("worktree"),
        Some(AgentWorkspace::ReadOnly { .. }) => Some("read_only"),
        None => None,
    }
}
