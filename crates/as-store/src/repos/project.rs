//! SQLite [`ProjectRepo`](as_app::ProjectRepo).

use crate::codec::{from_json, nanos_to_time, time_to_nanos, to_json};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, collect_rows};
use as_app::{AppError, AppResult, ProjectRepo};
use as_domain::{Project, ProjectId, ProjectName, Repo};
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
                "SELECT id, name, created_at_nanos, repos_json FROM projects WHERE id = ?1",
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
                .prepare(
                    "SELECT id, name, created_at_nanos, repos_json FROM projects
                     ORDER BY created_at_nanos ASC, id ASC",
                )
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
        blocking(&self.db, move |conn| {
            conn.execute(
                "INSERT INTO projects (id, name, created_at_nanos, repos_json)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO UPDATE SET
                   name = excluded.name,
                   created_at_nanos = excluded.created_at_nanos,
                   repos_json = excluded.repos_json",
                params![id, name, created, repos_json],
            )
            .map(|_| ())
            .map_err(StoreError::from)
            .map_err(AppError::from)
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
}

fn map_project(row: &rusqlite::Row<'_>) -> rusqlite::Result<Project> {
    let id_text: String = row.get(0)?;
    let name_text: String = row.get(1)?;
    let nanos: i64 = row.get(2)?;
    let repos_json: String = row.get(3)?;
    let id = id_text
        .parse::<ProjectId>()
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    let name = ProjectName::new(name_text)
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    let created_at = nanos_to_time(nanos)
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    let repos: Vec<Repo> = from_json(&repos_json)
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    let mut project = Project::new(id, name, created_at);
    project
        .set_repos(repos)
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    Ok(project)
}
