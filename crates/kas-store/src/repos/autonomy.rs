//! SQLite [`AutonomyRepo`](kas_app::ports::AutonomyRepo).

use crate::codec::{from_json, to_json};
use crate::db::Db;
use crate::repos::blocking;
use kas_app::ports::AutonomyRepo;
use kas_app::{AppError, AppResult};
use kas_domain::{AutonomyPolicy, AutonomyState, ProjectId};
use rusqlite::{OptionalExtension, params};

/// SQLite-backed autonomy store.
#[derive(Clone)]
pub struct SqliteAutonomyRepo {
    db: Db,
}

impl SqliteAutonomyRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct AutonomyRow {
    policy: AutonomyPolicy,
    state: AutonomyState,
}

#[async_trait::async_trait]
impl AutonomyRepo for SqliteAutonomyRepo {
    async fn get(&self, project: ProjectId) -> AppResult<Option<(AutonomyPolicy, AutonomyState)>> {
        let key = project.to_string();
        blocking(&self.db, move |conn| {
            let payload = conn
                .query_row(
                    "SELECT payload FROM project_autonomy WHERE project_id = ?1",
                    params![key],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(crate::error::StoreError::from)?;
            match payload {
                None => Ok(None),
                Some(json) => {
                    let row: AutonomyRow = from_json(&json).map_err(AppError::from)?;
                    Ok(Some((row.policy, row.state)))
                }
            }
        })
        .await
    }

    async fn save(
        &self,
        project: ProjectId,
        policy: &AutonomyPolicy,
        state: &AutonomyState,
    ) -> AppResult<()> {
        let key = project.to_string();
        let payload = to_json(&AutonomyRow {
            policy: policy.clone(),
            state: state.clone(),
        })
        .map_err(AppError::from)?;
        blocking(&self.db, move |conn| {
            crate::repos::execute_unit(
                conn,
                "INSERT INTO project_autonomy (project_id, payload)
                 VALUES (?1, ?2)
                 ON CONFLICT(project_id) DO UPDATE SET payload = excluded.payload",
                params![key, payload],
            )
        })
        .await
    }
}
