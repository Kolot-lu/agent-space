//! SQLite [`TemplateRepo`]: imported project templates.

use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, collect_rows};
use kas_app::{AppResult, StoredSource, StoredTemplate, TemplateRepo};
use rusqlite::{OptionalExtension, Row, params};

const COLUMNS: &str =
    "id, name, description, source_kind, source_location, source_subpath, imported_at, body";

/// SQLite-backed template repository.
#[derive(Clone)]
pub struct SqliteTemplateRepo {
    db: Db,
}

impl SqliteTemplateRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl TemplateRepo for SqliteTemplateRepo {
    async fn list(&self) -> AppResult<Vec<StoredTemplate>> {
        blocking(&self.db, |conn| {
            let mut stmt = conn
                .prepare(&format!(
                    "SELECT {COLUMNS} FROM templates ORDER BY imported_at DESC, id"
                ))
                .map_err(StoreError::from)?;
            let rows = collect_rows(stmt.query_map([], read_row).map_err(StoreError::from)?)?;
            Ok(rows)
        })
        .await
    }

    async fn get(&self, id: &str) -> AppResult<Option<StoredTemplate>> {
        let id = id.to_owned();
        blocking(&self.db, move |conn| {
            Ok(conn
                .query_row(
                    &format!("SELECT {COLUMNS} FROM templates WHERE id = ?1"),
                    params![id],
                    read_row,
                )
                .optional()
                .map_err(StoreError::from)?)
        })
        .await
    }

    async fn save(&self, template: &StoredTemplate) -> AppResult<()> {
        let template = template.clone();
        blocking(&self.db, move |conn| {
            let (kind, location, subpath) = match &template.source {
                StoredSource::File { path } => ("file", path.clone(), None),
                StoredSource::Git { url, path } => ("git", url.clone(), path.clone()),
            };
            conn.execute(
                "INSERT INTO templates
                     (id, name, description, source_kind, source_location, source_subpath,
                      imported_at, body)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET
                     name = excluded.name, description = excluded.description,
                     source_kind = excluded.source_kind,
                     source_location = excluded.source_location,
                     source_subpath = excluded.source_subpath,
                     imported_at = excluded.imported_at, body = excluded.body",
                params![
                    template.id,
                    template.name,
                    template.description,
                    kind,
                    location,
                    subpath,
                    template.imported_at,
                    template.body
                ],
            )
            .map_err(StoreError::from)?;
            Ok(())
        })
        .await
    }

    async fn delete(&self, id: &str) -> AppResult<()> {
        let id = id.to_owned();
        blocking(&self.db, move |conn| {
            conn.execute("DELETE FROM templates WHERE id = ?1", params![id])
                .map_err(StoreError::from)?;
            Ok(())
        })
        .await
    }
}

fn read_row(row: &Row<'_>) -> rusqlite::Result<StoredTemplate> {
    let kind: String = row.get(3)?;
    let location: String = row.get(4)?;
    let source = if kind == "git" {
        StoredSource::Git {
            url: location,
            path: row.get(5)?,
        }
    } else {
        StoredSource::File { path: location }
    };
    Ok(StoredTemplate {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        source,
        imported_at: row.get(6)?,
        body: row.get(7)?,
    })
}
