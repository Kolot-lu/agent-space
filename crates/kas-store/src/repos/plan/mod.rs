//! SQLite [`PlanRepo`](kas_app::ports::PlanRepo).

mod decode;

use crate::codec::{enum_text, time_to_nanos, to_json};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, column, execute_unit, query_mapped};
use decode::{decode_edge, decode_node, decode_phase};
use kas_app::ports::PlanRepo;
use kas_app::{AppError, AppResult};
use kas_domain::{
    MemoryRecordId, Phase, PhaseId, PlanEdge, PlanNode, PlanNodeId, PlanPath, ProjectId,
    Reconciliation, RepoId, SourceRef,
};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// SQLite-backed plan repository.
#[derive(Clone)]
pub struct SqlitePlanRepo {
    db: Db,
}

impl SqlitePlanRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[derive(Serialize, Deserialize)]
struct NodePayload {
    title: String,
    description: String,
    stack: Vec<String>,
    paths: Vec<PlanPath>,
    decisions: Vec<MemoryRecordId>,
    repo: Option<RepoId>,
    source: Option<SourceRef>,
    reconciliation: Option<Reconciliation>,
    reconciliation_accepted: bool,
}

#[derive(Serialize, Deserialize)]
struct PhasePayload {
    name: String,
    goal: String,
    exit_criteria: Vec<String>,
    created_at: OffsetDateTime,
}

#[async_trait::async_trait]
impl PlanRepo for SqlitePlanRepo {
    async fn save_node(&self, node: &PlanNode) -> AppResult<()> {
        let id = node.id().to_string();
        let project_id = node.project().to_string();
        let parent_id = node.parent().map(|parent| parent.to_string());
        let ord = i64::from(node.order());
        let kind = enum_text(node.kind())?;
        let payload = to_json(&NodePayload {
            title: node.title().to_owned(),
            description: node.description().to_owned(),
            stack: node.stack().to_vec(),
            paths: node.paths().to_vec(),
            decisions: node.decisions().to_vec(),
            repo: node.repo(),
            source: node.source().cloned(),
            reconciliation: node.reconciliation(),
            reconciliation_accepted: node.reconciliation_accepted(),
        })?;
        let created_at = time_to_nanos(node.created_at())?;
        let updated_at = time_to_nanos(node.updated_at())?;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO plan_nodes
                    (id, project_id, parent_id, ord, kind, payload, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET
                    project_id = excluded.project_id, parent_id = excluded.parent_id,
                    ord = excluded.ord, kind = excluded.kind, payload = excluded.payload,
                    created_at = excluded.created_at, updated_at = excluded.updated_at",
                params![
                    id, project_id, parent_id, ord, kind, payload, created_at, updated_at
                ],
            )
        })
        .await
    }

    async fn delete_nodes(&self, project: ProjectId, ids: &[PlanNodeId]) -> AppResult<()> {
        let project_id = project.to_string();
        let ids: Vec<String> = ids.iter().map(ToString::to_string).collect();
        blocking(&self.db, move |conn| {
            for id in &ids {
                execute_unit(
                    conn,
                    "DELETE FROM plan_nodes WHERE id = ?1 AND project_id = ?2",
                    params![id, project_id],
                )?;
            }
            Ok(())
        })
        .await
    }

    async fn nodes(&self, project: ProjectId) -> AppResult<Vec<PlanNode>> {
        let project_id = project.to_string();
        blocking(&self.db, move |conn| {
            query_mapped(
                conn,
                "SELECT id, project_id, parent_id, ord, kind, payload, created_at, updated_at
                 FROM plan_nodes WHERE project_id = ?1 ORDER BY parent_id, ord, id",
                params![project_id],
                |row| {
                    Ok((
                        column::<String>(row, 0)?,
                        column::<String>(row, 1)?,
                        column::<Option<String>>(row, 2)?,
                        column::<i64>(row, 3)?,
                        column::<String>(row, 4)?,
                        column::<String>(row, 5)?,
                        column::<i64>(row, 6)?,
                        column::<i64>(row, 7)?,
                    ))
                },
            )?
            .into_iter()
            .map(decode_node)
            .collect()
        })
        .await
    }

    async fn save_edge(&self, project: ProjectId, edge: &PlanEdge) -> AppResult<()> {
        write_edge(self.db.clone(), project, edge, true).await
    }

    async fn delete_edge(&self, project: ProjectId, edge: &PlanEdge) -> AppResult<()> {
        write_edge(self.db.clone(), project, edge, false).await
    }

    async fn edges(&self, project: ProjectId) -> AppResult<Vec<PlanEdge>> {
        let project_id = project.to_string();
        blocking(&self.db, move |conn| {
            query_mapped(
                conn,
                "SELECT from_id, to_id, kind FROM plan_edges WHERE project_id = ?1
                 ORDER BY from_id, to_id, kind",
                params![project_id],
                |row| {
                    Ok((
                        column::<String>(row, 0)?,
                        column::<String>(row, 1)?,
                        column::<String>(row, 2)?,
                    ))
                },
            )?
            .into_iter()
            .map(|(from, to, kind)| decode_edge(&from, &to, &kind))
            .collect()
        })
        .await
    }

    async fn save_phase(&self, phase: &Phase) -> AppResult<()> {
        let id = phase.id().to_string();
        let project_id = phase.project().to_string();
        let number = i64::from(phase.number());
        let payload = to_json(&PhasePayload {
            name: phase.name().to_owned(),
            goal: phase.goal().to_owned(),
            exit_criteria: phase.exit_criteria().to_vec(),
            created_at: phase.created_at(),
        })?;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO plan_phases (id, project_id, number, payload)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO UPDATE SET
                    project_id = excluded.project_id, number = excluded.number,
                    payload = excluded.payload",
                params![id, project_id, number, payload],
            )
        })
        .await
    }

    async fn delete_phase(&self, project: ProjectId, id: PhaseId) -> AppResult<()> {
        let project_id = project.to_string();
        let phase_id = id.to_string();
        blocking(&self.db, move |conn| {
            let changed = conn
                .execute(
                    "DELETE FROM plan_phases WHERE id = ?1 AND project_id = ?2",
                    params![phase_id, project_id],
                )
                .map_err(StoreError::from)?;
            if changed == 0 {
                return Err(AppError::NotFound {
                    entity: "phase",
                    id: phase_id,
                });
            }
            Ok(())
        })
        .await
    }

    async fn phases(&self, project: ProjectId) -> AppResult<Vec<Phase>> {
        let project_id = project.to_string();
        blocking(&self.db, move |conn| {
            query_mapped(
                conn,
                "SELECT id, project_id, number, payload FROM plan_phases
                 WHERE project_id = ?1 ORDER BY number, id",
                params![project_id],
                |row| {
                    Ok((
                        column::<String>(row, 0)?,
                        column::<String>(row, 1)?,
                        column::<i64>(row, 2)?,
                        column::<String>(row, 3)?,
                    ))
                },
            )?
            .into_iter()
            .map(|(id, project_id, number, payload)| {
                decode_phase(&id, &project_id, number, &payload)
            })
            .collect()
        })
        .await
    }
}

async fn write_edge(db: Db, project: ProjectId, edge: &PlanEdge, insert: bool) -> AppResult<()> {
    let project_id = project.to_string();
    let from_id = edge.from.to_string();
    let to_id = edge.to.to_string();
    let kind = enum_text(edge.kind)?;
    let sql = if insert {
        "INSERT OR IGNORE INTO plan_edges (project_id, from_id, to_id, kind) VALUES (?1, ?2, ?3, ?4)"
    } else {
        "DELETE FROM plan_edges WHERE project_id = ?1 AND from_id = ?2 AND to_id = ?3 AND kind = ?4"
    };
    blocking(&db, move |conn: &mut Connection| {
        execute_unit(conn, sql, params![project_id, from_id, to_id, kind])
    })
    .await
}
