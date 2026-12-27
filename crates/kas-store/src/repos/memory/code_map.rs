//! SQLite [`CodeMapRepo`](kas_app::CodeMapRepo).

use super::code_map_sql::{
    decode_outlines, encode_symbols, insert_symbol, load_files, load_outline_rows, load_symbols,
    load_top_folders,
};
use super::names::{enum_text, json_text};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, execute_unit, query_mapped, sql_limit};
use kas_app::ports::CodeMapRepo;
use kas_app::{AppError, AppResult};
use kas_domain::{BlobHash, FileIndex, ProjectId, RepoId, Symbol};
use rusqlite::params;

/// SQLite-backed derived code map.
#[derive(Clone)]
pub struct SqliteCodeMapRepo {
    db: Db,
}

impl SqliteCodeMapRepo {
    /// Wraps the shared store connection.
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl CodeMapRepo for SqliteCodeMapRepo {
    async fn file_blobs(
        &self,
        project: ProjectId,
        repo: RepoId,
    ) -> AppResult<Vec<(String, BlobHash)>> {
        let project = project.to_string();
        let repo = repo.to_string();
        blocking(&self.db, move |conn| {
            query_mapped(
                conn,
                "SELECT path, blob FROM code_files
                 WHERE project_id = ?1 AND repo_id = ?2
                 ORDER BY path",
                params![project, repo],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )?
            .into_iter()
            .map(|(path, blob)| {
                let hash = BlobHash::new(blob)
                    .map_err(|err| AppError::Storage(format!("code file `{path}` blob: {err}")))?;
                Ok((path, hash))
            })
            .collect()
        })
        .await
    }

    async fn save_file(&self, project: ProjectId, repo: RepoId, file: &FileIndex) -> AppResult<()> {
        let project = project.to_string();
        let repo = repo.to_string();
        let path = file.path.clone();
        let blob = file.blob.as_str().to_owned();
        let language = enum_text(file.language)?;
        let refs = json_text(&file.references)?;
        let symbols = encode_symbols(&file.symbols)?;
        blocking(&self.db, move |conn| {
            let tx = conn.transaction().map_err(StoreError::from)?;
            execute_unit(
                &tx,
                "INSERT INTO code_files (project_id, repo_id, path, blob, language, refs_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(project_id, repo_id, path) DO UPDATE SET
                    blob = excluded.blob,
                    language = excluded.language,
                    refs_json = excluded.refs_json",
                params![project, repo, path, blob, language, refs],
            )?;
            execute_unit(
                &tx,
                "DELETE FROM code_symbols
                 WHERE project_id = ?1 AND repo_id = ?2 AND path = ?3",
                params![project, repo, path],
            )?;
            for symbol in symbols {
                insert_symbol(&tx, &project, &repo, &path, &symbol)?;
            }
            tx.commit().map_err(StoreError::from)?;
            Ok(())
        })
        .await
    }

    async fn remove_files(
        &self,
        project: ProjectId,
        repo: RepoId,
        paths: &[String],
    ) -> AppResult<()> {
        let project = project.to_string();
        let repo = repo.to_string();
        let paths = paths.to_vec();
        blocking(&self.db, move |conn| {
            let tx = conn.transaction().map_err(StoreError::from)?;
            for path in paths {
                execute_unit(
                    &tx,
                    "DELETE FROM code_files
                     WHERE project_id = ?1 AND repo_id = ?2 AND path = ?3",
                    params![project, repo, path],
                )?;
            }
            tx.commit().map_err(StoreError::from)?;
            Ok(())
        })
        .await
    }

    async fn files(&self, project: ProjectId) -> AppResult<Vec<FileIndex>> {
        let project = project.to_string();
        blocking(&self.db, move |conn| load_files(conn, &project)).await
    }

    async fn set_ranks(
        &self,
        project: ProjectId,
        ranks: &[(RepoId, String, String, f64)],
    ) -> AppResult<()> {
        let project = project.to_string();
        let ranks: Vec<(String, String, String, f64)> = ranks
            .iter()
            .map(|(repo, path, qualified, rank)| {
                (repo.to_string(), path.clone(), qualified.clone(), *rank)
            })
            .collect();
        blocking(&self.db, move |conn| {
            let tx = conn.transaction().map_err(StoreError::from)?;
            for (repo, path, qualified, rank) in ranks {
                execute_unit(
                    &tx,
                    "UPDATE code_symbols SET rank = ?1
                     WHERE project_id = ?2 AND repo_id = ?3 AND path = ?4 AND qualified = ?5",
                    params![rank, project, repo, path, qualified],
                )?;
            }
            tx.commit().map_err(StoreError::from)?;
            Ok(())
        })
        .await
    }

    async fn symbols(
        &self,
        project_id: ProjectId,
        repo_filter: Option<RepoId>,
        prefix: Option<&str>,
        max: usize,
    ) -> AppResult<Vec<Symbol>> {
        let project = project_id.to_string();
        let repo = repo_filter.map(|id| id.to_string());
        let path_prefix = prefix.map(ToOwned::to_owned);
        let limit = sql_limit(max);
        blocking(&self.db, move |conn| {
            load_symbols(conn, &project, repo, path_prefix, limit)
        })
        .await
    }

    async fn symbol_outlines(
        &self,
        project: ProjectId,
        repo: Option<RepoId>,
    ) -> AppResult<Vec<Symbol>> {
        let project = project.to_string();
        let repo = repo.map(|id| id.to_string());
        let db = self.db.clone();
        tokio::task::spawn_blocking(move || {
            // The guard is a temporary: the shared connection is free before decoding starts.
            let rows = load_outline_rows(&*db.lock()?, &project, repo)?;
            decode_outlines(rows)
        })
        .await
        .map_err(StoreError::from)?
    }

    async fn top_folders(&self, project: ProjectId) -> AppResult<Vec<String>> {
        let project = project.to_string();
        blocking(&self.db, move |conn| load_top_folders(conn, &project)).await
    }
}
