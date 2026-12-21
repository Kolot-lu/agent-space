//! SQLite [`SummaryRepo`](kas_app::SummaryRepo).

use crate::codec::{nanos_to_time, time_to_nanos};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, execute_unit};
use kas_app::ports::SummaryRepo;
use kas_app::{AppError, AppResult};
use kas_domain::{ModuleSummary, ProjectId, RepoId};
use rusqlite::{OptionalExtension, params};

/// SQLite-backed module summary store.
#[derive(Clone)]
pub struct SqliteSummaryRepo {
    db: Db,
}

impl SqliteSummaryRepo {
    /// Wraps the shared store connection.
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl SummaryRepo for SqliteSummaryRepo {
    async fn save(&self, summary: &ModuleSummary) -> AppResult<()> {
        let project = summary.project.to_string();
        let repo = summary.repo.to_string();
        let path = summary.path.clone();
        let text = summary.text.clone();
        let source_hash = summary.source_hash.clone();
        let generated_at = time_to_nanos(summary.generated_at).map_err(AppError::from)?;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO module_summaries
                    (project_id, repo_id, path, text, source_hash, generated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(project_id, repo_id, path) DO UPDATE SET
                    text = excluded.text,
                    source_hash = excluded.source_hash,
                    generated_at = excluded.generated_at",
                params![project, repo, path, text, source_hash, generated_at],
            )
        })
        .await
    }

    async fn get(
        &self,
        project: ProjectId,
        repo: RepoId,
        path: &str,
    ) -> AppResult<Option<ModuleSummary>> {
        let project_id = project.to_string();
        let repo_id = repo.to_string();
        let path = path.to_owned();
        blocking(&self.db, move |conn| {
            let row = conn
                .query_row(
                    "SELECT text, source_hash, generated_at FROM module_summaries
                     WHERE project_id = ?1 AND repo_id = ?2 AND path = ?3",
                    params![project_id, repo_id, path],
                    |row| {
                        Ok((
                            crate::repos::column::<String>(row, 0)?,
                            crate::repos::column::<String>(row, 1)?,
                            crate::repos::column::<i64>(row, 2)?,
                        ))
                    },
                )
                .optional()
                .map_err(StoreError::from)?;
            row.map(|(text, source_hash, generated_at)| {
                Ok(ModuleSummary {
                    project,
                    repo,
                    path,
                    text,
                    source_hash,
                    generated_at: nanos_to_time(generated_at).map_err(AppError::from)?,
                })
            })
            .transpose()
        })
        .await
    }
}
