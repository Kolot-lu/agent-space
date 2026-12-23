//! SQLite [`PreviewRepo`](kas_app::PreviewRepo).

use crate::codec::time_to_nanos;
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, collect_rows, execute_unit};
use kas_app::{AppError, AppResult, PreviewRepo, ScreenshotLink};
use kas_domain::{AgentId, AttachmentId};
use rusqlite::{OptionalExtension, params};

/// SQLite-backed Preview screenshots and settings.
#[derive(Clone)]
pub struct SqlitePreviewRepo {
    db: Db,
}

impl SqlitePreviewRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl PreviewRepo for SqlitePreviewRepo {
    async fn save_screenshot(&self, link: &ScreenshotLink) -> AppResult<()> {
        let attachment = link.attachment.to_string();
        let agent = link.agent.to_string();
        let port = i64::from(link.port);
        let path = link.path.clone();
        let created_at = time_to_nanos(link.created_at)
            .map_err(AppError::from)?
            .to_string();
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO preview_screenshots (attachment_id, agent_id, port, path, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(attachment_id) DO UPDATE SET
                    agent_id = excluded.agent_id,
                    port = excluded.port,
                    path = excluded.path,
                    created_at = excluded.created_at",
                params![attachment, agent, port, path, created_at],
            )
        })
        .await
    }

    async fn list_screenshots(&self, agent: AgentId, limit: usize) -> AppResult<Vec<AttachmentId>> {
        let agent = agent.to_string();
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        blocking(&self.db, move |conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT attachment_id FROM preview_screenshots
                     WHERE agent_id = ?1
                     ORDER BY CAST(created_at AS INTEGER) DESC, attachment_id DESC
                     LIMIT ?2",
                )
                .map_err(StoreError::from)?;
            let rows = stmt
                .query_map(params![agent, limit], |row| row.get::<_, String>(0))
                .map_err(StoreError::from)?;
            collect_rows(rows)?
                .into_iter()
                .map(|raw| raw.parse::<AttachmentId>().map_err(AppError::from))
                .collect()
        })
        .await
    }

    async fn browser_path(&self) -> AppResult<Option<String>> {
        blocking(&self.db, move |conn| {
            let found: Option<Option<String>> = conn
                .query_row(
                    "SELECT browser_path FROM preview_settings WHERE id = 1",
                    [],
                    |row| row.get(0),
                )
                .optional()
                .map_err(StoreError::from)?;
            Ok(found.flatten())
        })
        .await
    }

    async fn set_browser_path(&self, path: Option<String>) -> AppResult<()> {
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO preview_settings (id, browser_path) VALUES (1, ?1)
                 ON CONFLICT(id) DO UPDATE SET browser_path = excluded.browser_path",
                params![path],
            )
        })
        .await
    }
}
