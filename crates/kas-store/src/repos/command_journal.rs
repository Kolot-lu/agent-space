//! SQLite [`CommandJournalRepo`](kas_app::ports::CommandJournalRepo).

use crate::codec::time_to_nanos;
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, execute_unit};
use kas_app::ports::CommandJournalRepo;
use kas_app::{AppError, AppResult};
use kas_domain::{CommandId, CommandRun};
use rusqlite::params;

/// SQLite-backed journal of command runs that have not ended.
#[derive(Clone)]
pub struct SqliteCommandJournalRepo {
    db: Db,
}

impl SqliteCommandJournalRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

fn corrupt(err: &serde_json::Error) -> AppError {
    AppError::Storage(format!("command journal entry: {err}"))
}

#[async_trait::async_trait]
impl CommandJournalRepo for SqliteCommandJournalRepo {
    async fn save(&self, run: &CommandRun) -> AppResult<()> {
        let id = run.id().to_string();
        let project = run.project().to_string();
        let queued_at = time_to_nanos(run.queued_at()).map_err(AppError::from)?;
        let body = serde_json::to_string(run).map_err(|err| corrupt(&err))?;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO command_journal (id, project_id, queued_at, run)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO UPDATE SET run = excluded.run",
                params![id, project, queued_at, body],
            )
        })
        .await
    }

    async fn remove(&self, id: CommandId) -> AppResult<()> {
        let id = id.to_string();
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "DELETE FROM command_journal WHERE id = ?1",
                params![id],
            )
        })
        .await
    }

    async fn list(&self) -> AppResult<Vec<CommandRun>> {
        let bodies = blocking(&self.db, |conn| {
            let mut statement = conn
                .prepare("SELECT run FROM command_journal ORDER BY queued_at, id")
                .map_err(StoreError::from)?;
            let rows = statement
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(StoreError::from)?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|err| AppError::from(StoreError::from(err)))
        })
        .await?;
        // An entry another build cannot read is skipped, so it does not hide the others.
        Ok(bodies
            .iter()
            .filter_map(|body| serde_json::from_str(body).ok())
            .collect())
    }
}
