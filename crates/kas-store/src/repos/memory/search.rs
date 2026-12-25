//! SQLite [`SearchIndex`](kas_app::SearchIndex).

use super::names::{encode_source, enum_text};
use super::search_keys::{rekey, wants_vector_sql};
use super::search_query::{check_dim, check_vector, fts_match_query, keyword_search, load_chunks};
use super::vectors;
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, execute_unit, query_mapped, sql_limit};
use kas_app::AppResult;
use kas_app::ports::{EmbedModel, SearchIndex};
use kas_domain::{Chunk, ProjectId, SearchKind};
use rusqlite::{OptionalExtension, params};

/// SQLite-backed FTS5 + sqlite-vec search index.
#[derive(Clone)]
pub struct SqliteSearchIndex {
    db: Db,
}

impl SqliteSearchIndex {
    /// Wraps the shared store connection.
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl SearchIndex for SqliteSearchIndex {
    async fn upsert_chunks(&self, project: ProjectId, chunks: &[Chunk]) -> AppResult<()> {
        let project = project.to_string();
        let encoded = chunks
            .iter()
            .map(encode_chunk)
            .collect::<AppResult<Vec<_>>>()?;
        blocking(&self.db, move |conn| {
            let tx = conn.transaction().map_err(StoreError::from)?;
            for chunk in encoded {
                upsert_one(&tx, &project, &chunk)?;
            }
            tx.commit().map_err(StoreError::from)?;
            Ok(())
        })
        .await
    }

    async fn remove_chunks(&self, project: ProjectId, keys: &[String]) -> AppResult<()> {
        let project = project.to_string();
        let keys = keys.to_vec();
        blocking(&self.db, move |conn| {
            let tx = conn.transaction().map_err(StoreError::from)?;
            vectors::drop_vectors(&tx, &project, &keys)?;
            for key in keys {
                execute_unit(
                    &tx,
                    "DELETE FROM search_chunks WHERE project_id = ?1 AND key = ?2",
                    params![project, key],
                )?;
            }
            tx.commit().map_err(StoreError::from)?;
            Ok(())
        })
        .await
    }

    async fn keyword(
        &self,
        project_id: ProjectId,
        text: &str,
        kind_filter: &[SearchKind],
        max_hits: usize,
    ) -> AppResult<Vec<String>> {
        let Some(match_query) = fts_match_query(text) else {
            return Ok(Vec::new());
        };
        let project = project_id.to_string();
        let kinds = kind_filter
            .iter()
            .copied()
            .map(enum_text)
            .collect::<AppResult<Vec<_>>>()?;
        let limit = sql_limit(max_hits);
        blocking(&self.db, move |conn| {
            keyword_search(conn, &project, &match_query, &kinds, limit)
        })
        .await
    }

    async fn chunks(&self, project: ProjectId, keys: &[String]) -> AppResult<Vec<Chunk>> {
        let project = project.to_string();
        let keys = keys.to_vec();
        blocking(&self.db, move |conn| load_chunks(conn, &project, &keys)).await
    }

    async fn unembedded(
        &self,
        project_id: ProjectId,
        embed_model: &EmbedModel,
        max_hits: usize,
    ) -> AppResult<Vec<Chunk>> {
        let project = project_id.to_string();
        let model_id = embed_model.id.clone();
        let dim = embed_model.dim;
        let limit = sql_limit(max_hits);
        let wanted = wants_vector_sql("c")?;
        blocking(&self.db, move |conn| {
            let keys = query_mapped(
                conn,
                &format!(
                    "SELECT c.key FROM search_chunks c
                     WHERE c.project_id = ?1
                       AND {wanted}
                       AND c.key NOT IN (
                            SELECT chunk_key FROM vector_keys
                            WHERE project_id = ?1 AND model = ?2 AND dim = ?3
                       )
                     ORDER BY c.key
                     LIMIT ?4"
                ),
                params![project, model_id, dim, limit],
                |row| row.get::<_, String>(0),
            )?;
            load_chunks(conn, &project, &keys)
        })
        .await
    }

    async fn store_vectors(
        &self,
        project_id: ProjectId,
        embed_model: &EmbedModel,
        pairs: &[(String, Vec<f32>)],
    ) -> AppResult<()> {
        check_dim(
            embed_model,
            pairs.iter().map(|(_, vector)| vector.as_slice()),
        )?;
        let project = project_id.to_string();
        let model = embed_model.clone();
        let vectors = pairs.to_vec();
        blocking(&self.db, move |conn| {
            let tx = conn.transaction().map_err(StoreError::from)?;
            for (key, vector) in vectors {
                let kind: Option<String> = tx
                    .query_row(
                        "SELECT kind FROM search_chunks WHERE project_id = ?1 AND key = ?2",
                        params![project, key],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(StoreError::from)?;
                let Some(kind) = kind else {
                    continue;
                };
                vectors::store_one(&tx, &project, &model, &key, &kind, &vector)?;
            }
            tx.commit().map_err(StoreError::from)?;
            Ok(())
        })
        .await
    }

    async fn nearest(
        &self,
        project_id: ProjectId,
        embed_model: &EmbedModel,
        query_vec: &[f32],
        kind_filter: &[SearchKind],
        max_hits: usize,
    ) -> AppResult<Vec<String>> {
        check_vector(embed_model, query_vec)?;
        let project = project_id.to_string();
        let model = embed_model.clone();
        let vector = query_vec.to_vec();
        let kinds = kind_filter.to_vec();
        blocking(&self.db, move |conn| {
            vectors::nearest_keys(conn, &project, &model, &vector, &kinds, max_hits)
        })
        .await
    }

    async fn coverage(&self, project: ProjectId, model: &EmbedModel) -> AppResult<(u64, u64)> {
        let model = model.clone();
        blocking(&self.db, move |conn| {
            vectors::coverage(conn, project, &model)
        })
        .await
    }

    async fn rekey_chunks(&self, project: ProjectId, pairs: &[(String, String)]) -> AppResult<u64> {
        let project = project.to_string();
        let pairs = pairs.to_vec();
        blocking(&self.db, move |conn| {
            let tx = conn.transaction().map_err(StoreError::from)?;
            let moved = rekey(&tx, &project, &pairs)?;
            tx.commit().map_err(StoreError::from)?;
            Ok(moved)
        })
        .await
    }

    async fn chunk_keys(&self, project: ProjectId, prefix: &str) -> AppResult<Vec<String>> {
        let project = project.to_string();
        let pattern = like_prefix(prefix);
        blocking(&self.db, move |conn| {
            query_mapped(
                conn,
                "SELECT key FROM search_chunks
                 WHERE project_id = ?1 AND key LIKE ?2 ESCAPE '\\'
                 ORDER BY key",
                params![project, pattern],
                |row| row.get::<_, String>(0),
            )
        })
        .await
    }
}

fn like_prefix(prefix: &str) -> String {
    let mut escaped = String::with_capacity(prefix.len().saturating_add(1));
    for ch in prefix.chars() {
        if matches!(ch, '%' | '_' | '\\') {
            escaped.push('\\');
        }
        escaped.push(ch);
    }
    escaped.push('%');
    escaped
}

struct EncodedChunk {
    key: String,
    kind: String,
    source: String,
    path: Option<String>,
    repo: Option<String>,
    title: String,
    text: String,
}

fn encode_chunk(chunk: &Chunk) -> AppResult<EncodedChunk> {
    Ok(EncodedChunk {
        key: chunk.key.clone(),
        kind: enum_text(chunk.kind)?,
        source: encode_source(&chunk.source)?,
        path: chunk.path.clone(),
        repo: chunk.repo.map(|id| id.to_string()),
        title: chunk.title.clone(),
        text: chunk.text.clone(),
    })
}

fn upsert_one(conn: &rusqlite::Connection, project: &str, chunk: &EncodedChunk) -> AppResult<()> {
    let previous: Option<(String, String)> = conn
        .query_row(
            "SELECT title, text FROM search_chunks WHERE project_id = ?1 AND key = ?2",
            params![project, chunk.key],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(StoreError::from)?;
    execute_unit(
        conn,
        "INSERT INTO search_chunks (project_id, key, kind, source, path, repo_id, title, text)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(project_id, key) DO UPDATE SET
            kind = excluded.kind,
            source = excluded.source,
            path = excluded.path,
            repo_id = excluded.repo_id,
            title = excluded.title,
            text = excluded.text",
        params![
            project,
            chunk.key,
            chunk.kind,
            chunk.source,
            chunk.path,
            chunk.repo,
            chunk.title,
            chunk.text
        ],
    )?;
    if previous.is_some_and(|(title, text)| title != chunk.title || text != chunk.text) {
        vectors::drop_vectors(conn, project, std::slice::from_ref(&chunk.key))?;
    }
    Ok(())
}
