//! Hybrid memory search (`search`): keyword + vector lists, RRF, boosts, keyword-only fallback.

use super::rank::{RRF_K, RecordMeta, ScoredChunk, apply_boosts, filter_live, rrf_merge};
use super::{MemoryService, lookup_project};
use crate::ports::{EmbedMode, EmbedModel, EmbedderStatus};
use crate::{AppError, AppResult};
use kas_domain::{
    Chunk, ChunkSource, MemoryQuery, MemoryRecordId, ProjectId, SearchHit, SearchMode,
    SearchResults,
};
use std::collections::HashMap;

/// Candidate depth for each of the keyword and vector lists.
const CANDIDATE_LIMIT: usize = 50;
/// Maximum characters kept in a hit snippet, including the ellipsis when cut.
const SNIPPET_CHARS: usize = 300;

impl MemoryService {
    /// Hybrid search over project memory, falling back to keyword-only when vectors are unavailable.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] for an unknown project, [`AppError::Validation`] when
    /// `query.text` is blank after trimming, or port failures. Vector-side failures are logged
    /// and the search continues keyword-only.
    pub async fn search(&self, project: ProjectId, query: MemoryQuery) -> AppResult<SearchResults> {
        lookup_project(&self.deps, project).await?;
        let cap = query.clamped_limit();
        let (hits, mode) = self.ranked_hits(project, query, cap).await?;
        Ok(SearchResults { hits, mode })
    }

    /// Ranked live hits without the MCP default clamp of 50. `cap` is applied after sorting.
    pub(in crate::services::memory) async fn ranked_hits(
        &self,
        project: ProjectId,
        query: MemoryQuery,
        cap: usize,
    ) -> AppResult<(Vec<SearchHit>, SearchMode)> {
        let text = query.text.trim();
        if text.is_empty() {
            return Err(AppError::Validation("query text must not be blank".into()));
        }
        let (lists, mode) = self.candidate_lists(project, text, &query).await?;
        let mut hits = self.scored_hits(project, &lists).await?;
        filter_live(&mut hits);
        filter_repo(&mut hits, &query);
        apply_boosts(&mut hits, &query, self.deps.clock.now());
        sort_hits(&mut hits);
        hits.truncate(cap);
        Ok((hits.into_iter().map(to_hit).collect(), mode))
    }

    async fn candidate_lists(
        &self,
        project: ProjectId,
        text: &str,
        query: &MemoryQuery,
    ) -> AppResult<(Vec<Vec<String>>, SearchMode)> {
        let keyword = self
            .memory
            .search
            .keyword(project, text, &query.kinds, CANDIDATE_LIMIT)
            .await?;
        let mut lists = vec![keyword];
        if let Some(vector_keys) = self.vector_keys(project, text, query).await? {
            lists.push(vector_keys);
            Ok((lists, SearchMode::Hybrid))
        } else {
            Ok((lists, SearchMode::KeywordOnly))
        }
    }

    async fn vector_keys(
        &self,
        project: ProjectId,
        text: &str,
        query: &MemoryQuery,
    ) -> AppResult<Option<Vec<String>>> {
        if self.memory.embedder.status().await != EmbedderStatus::Ready {
            return Ok(None);
        }
        let model = self.memory.embedder.model();
        let (embedded, _) = self.memory.search.coverage(project, &model).await?;
        if embedded == 0 {
            return Ok(None);
        }
        match self.embed_nearest(project, text, query, &model).await {
            Ok(keys) => Ok(Some(keys)),
            Err(err) => {
                tracing::warn!(%err, "memory vector search failed; continuing keyword-only");
                Ok(None)
            }
        }
    }

    async fn embed_nearest(
        &self,
        project: ProjectId,
        text: &str,
        query: &MemoryQuery,
        model: &EmbedModel,
    ) -> AppResult<Vec<String>> {
        let vectors = self
            .memory
            .embedder
            .embed(&[text.to_owned()], EmbedMode::Query)
            .await?;
        let Some(vector) = vectors.into_iter().next() else {
            return Err(AppError::Provider(
                "embedder returned no query vector".into(),
            ));
        };
        self.memory
            .search
            .nearest(project, model, &vector, &query.kinds, CANDIDATE_LIMIT)
            .await
    }

    async fn scored_hits(
        &self,
        project: ProjectId,
        lists: &[Vec<String>],
    ) -> AppResult<Vec<ScoredChunk>> {
        let fused = rrf_merge(lists, RRF_K);
        let keys: Vec<String> = fused.iter().map(|(key, _)| key.clone()).collect();
        let loaded = self.memory.search.chunks(project, &keys).await?;
        let by_key: HashMap<String, Chunk> = loaded
            .into_iter()
            .map(|chunk| (chunk.key.clone(), chunk))
            .collect();
        let mut hits = Vec::new();
        for (key, score) in fused {
            let Some(chunk) = by_key.get(&key).cloned() else {
                continue;
            };
            let Some(record) = self.chunk_record(project, &chunk).await? else {
                continue;
            };
            hits.push(ScoredChunk {
                chunk,
                score,
                record: record.into_meta(),
            });
        }
        Ok(hits)
    }

    async fn chunk_record(
        &self,
        project: ProjectId,
        chunk: &Chunk,
    ) -> AppResult<Option<ChunkRecord>> {
        match chunk.source {
            ChunkSource::Record(id) => self.owned_record_meta(project, id).await,
            ChunkSource::Symbol { .. } | ChunkSource::Summary { .. } | ChunkSource::Plan(_) => {
                Ok(Some(ChunkRecord::Plain))
            }
        }
    }

    async fn owned_record_meta(
        &self,
        project: ProjectId,
        id: MemoryRecordId,
    ) -> AppResult<Option<ChunkRecord>> {
        let Some(record) = self.memory.records.get(id).await? else {
            return Ok(None);
        };
        if record.project() != project {
            return Ok(None);
        }
        Ok(Some(ChunkRecord::Authored(RecordMeta {
            status: record.status(),
            tags: record.tags().to_vec(),
            created_at: record.created_at(),
        })))
    }
}

enum ChunkRecord {
    Plain,
    Authored(RecordMeta),
}

impl ChunkRecord {
    fn into_meta(self) -> Option<RecordMeta> {
        match self {
            Self::Plain => None,
            Self::Authored(meta) => Some(meta),
        }
    }
}

fn sort_hits(hits: &mut [ScoredChunk]) {
    hits.sort_by(|left, right| {
        right
            .score
            .partial_cmp(&left.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
}

fn to_hit(hit: ScoredChunk) -> SearchHit {
    SearchHit {
        source: hit.chunk.source,
        kind: hit.chunk.kind,
        title: hit.chunk.title,
        snippet: snippet(&hit.chunk.text),
        path: hit.chunk.path,
        repo: hit.chunk.repo,
        score: hit.score,
    }
}

fn filter_repo(hits: &mut Vec<super::rank::ScoredChunk>, query: &MemoryQuery) {
    let Some(repo) = query.repo else {
        return;
    };
    hits.retain(|hit| hit.chunk.repo.is_none() || hit.chunk.repo == Some(repo));
}

/// Cuts `text` to a search snippet of at most 300 characters.
pub(crate) fn snippet(text: &str) -> String {
    if text.chars().count() <= SNIPPET_CHARS {
        return text.to_owned();
    }
    let keep = SNIPPET_CHARS.saturating_sub(1);
    let mut cut: String = text.chars().take(keep).collect();
    cut.push('…');
    cut
}
