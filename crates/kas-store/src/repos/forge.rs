//! SQLite [`ForgeLinkRepo`](kas_app::ports::ForgeLinkRepo).

use crate::codec;
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, execute_unit, query_mapped};
use kas_app::{AppError, AppResult, ports::ForgeLinkRepo};
use kas_domain::{ForgeLink, ForgeLinkId, ProjectId, RepoId, TaskId};
use kas_domain::{NewForgeLink, RestoreForgeLink};
use rusqlite::OptionalExtension;
use rusqlite::params;

const COLS: &str = "id, project_id, task_id, repo_id, kind, detail, number, url, state, ci, blocked, synced_at, cursor";

/// SQLite-backed forge-link store.
#[derive(Clone)]
pub struct SqliteForgeLinkRepo {
    db: Db,
}

impl SqliteForgeLinkRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

struct Row {
    id: String,
    project: String,
    task: String,
    repo: String,
    kind: String,
    detail: String,
    number: i64,
    url: String,
    state: String,
    ci: String,
    blocked: Option<String>,
    synced_at: i64,
    cursor: Option<String>,
}

fn read_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Row> {
    Ok(Row {
        id: row.get(0)?,
        project: row.get(1)?,
        task: row.get(2)?,
        repo: row.get(3)?,
        kind: row.get(4)?,
        detail: row.get(5)?,
        number: row.get(6)?,
        url: row.get(7)?,
        state: row.get(8)?,
        ci: row.get(9)?,
        blocked: row.get(10)?,
        synced_at: row.get(11)?,
        cursor: row.get(12)?,
    })
}

fn decode(row: Row) -> AppResult<ForgeLink> {
    let number = u64::try_from(row.number)
        .map_err(|_| AppError::Storage("forge link number out of range".into()))?;
    ForgeLink::restore(RestoreForgeLink {
        inner: NewForgeLink {
            id: codec::parse_id(&row.id, "forge link")?,
            project: codec::parse_id(&row.project, "project")?,
            task: codec::parse_id(&row.task, "task")?,
            repo: codec::parse_id(&row.repo, "repo")?,
            kind: codec::from_json(&row.detail).map_err(AppError::from)?,
            number,
            url: row.url,
            state: codec::parse_enum(&row.state, "forge link state")?,
            ci: codec::from_json(&row.ci).map_err(AppError::from)?,
            blocked: row.blocked,
            synced_at: codec::nanos_to_time(row.synced_at).map_err(AppError::from)?,
            cursor: row.cursor,
        },
    })
    .map_err(AppError::from)
}

fn encode(link: &ForgeLink) -> AppResult<Row> {
    Ok(Row {
        id: link.id().to_string(),
        project: link.project().to_string(),
        task: link.task().to_string(),
        repo: link.repo().to_string(),
        kind: link.kind().tag().to_owned(),
        detail: codec::to_json(link.kind()).map_err(AppError::from)?,
        number: i64::try_from(link.number())
            .map_err(|_| AppError::Storage("forge link number out of range".into()))?,
        url: link.url().to_owned(),
        state: codec::enum_text(link.state())?,
        ci: codec::to_json(link.ci()).map_err(AppError::from)?,
        blocked: link.blocked().map(str::to_owned),
        synced_at: codec::time_to_nanos(link.synced_at()).map_err(AppError::from)?,
        cursor: link.cursor().map(str::to_owned),
    })
}

fn row_params(row: &Row) -> [&dyn rusqlite::ToSql; 13] {
    [
        &row.id,
        &row.project,
        &row.task,
        &row.repo,
        &row.kind,
        &row.detail,
        &row.number,
        &row.url,
        &row.state,
        &row.ci,
        &row.blocked,
        &row.synced_at,
        &row.cursor,
    ]
}

fn list_where(conn: &rusqlite::Connection, filter: &str, key: &str) -> AppResult<Vec<ForgeLink>> {
    let sql = format!(
        "SELECT {COLS} FROM forge_links WHERE {filter} = ?1 ORDER BY synced_at ASC, id ASC"
    );
    query_mapped(conn, &sql, params![key], read_row)?
        .into_iter()
        .map(decode)
        .collect()
}

#[async_trait::async_trait]
impl ForgeLinkRepo for SqliteForgeLinkRepo {
    async fn insert(&self, link: &ForgeLink) -> AppResult<()> {
        let row = encode(link)?;
        blocking(&self.db, move |conn| {
            let taken: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM forge_links WHERE id = ?1",
                    params![row.id],
                    |found| found.get(0),
                )
                .map_err(StoreError::from)?;
            if taken > 0 {
                return Err(AppError::AlreadyExists {
                    entity: "forge_link",
                    id: row.id,
                });
            }
            execute_unit(
                conn,
                &format!(
                    "INSERT INTO forge_links ({COLS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)"
                ),
                row_params(&row),
            )
        })
        .await
    }

    async fn update(&self, link: &ForgeLink) -> AppResult<()> {
        let row = encode(link)?;
        blocking(&self.db, move |conn| {
            let changed = conn
                .execute(
                    "UPDATE forge_links SET
                        project_id = ?2, task_id = ?3, repo_id = ?4, kind = ?5, detail = ?6,
                        number = ?7, url = ?8, state = ?9, ci = ?10, blocked = ?11,
                        synced_at = ?12, cursor = ?13
                     WHERE id = ?1",
                    row_params(&row),
                )
                .map_err(StoreError::from)?;
            if changed == 0 {
                return Err(AppError::NotFound {
                    entity: "forge_link",
                    id: row.id,
                });
            }
            Ok(())
        })
        .await
    }

    async fn get(&self, id: ForgeLinkId) -> AppResult<Option<ForgeLink>> {
        let key = id.to_string();
        blocking(&self.db, move |conn| {
            let sql = format!("SELECT {COLS} FROM forge_links WHERE id = ?1");
            conn.query_row(&sql, params![key], read_row)
                .optional()
                .map_err(StoreError::from)?
                .map(decode)
                .transpose()
        })
        .await
    }

    async fn list_project(&self, project: ProjectId) -> AppResult<Vec<ForgeLink>> {
        let key = project.to_string();
        blocking(&self.db, move |conn| list_where(conn, "project_id", &key)).await
    }

    async fn list_task(&self, task: TaskId) -> AppResult<Vec<ForgeLink>> {
        let key = task.to_string();
        blocking(&self.db, move |conn| list_where(conn, "task_id", &key)).await
    }

    async fn find_issue(
        &self,
        project: ProjectId,
        repo: RepoId,
        number: u64,
    ) -> AppResult<Option<ForgeLink>> {
        let (project, repo) = (project.to_string(), repo.to_string());
        let number = i64::try_from(number)
            .map_err(|_| AppError::Storage("forge link number out of range".into()))?;
        blocking(&self.db, move |conn| {
            let sql = format!(
                "SELECT {COLS} FROM forge_links
                 WHERE project_id = ?1 AND repo_id = ?2 AND kind = 'issue' AND number = ?3"
            );
            conn.query_row(&sql, params![project, repo, number], read_row)
                .optional()
                .map_err(StoreError::from)?
                .map(decode)
                .transpose()
        })
        .await
    }
}
