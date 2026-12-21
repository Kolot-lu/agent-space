//! UI search and browse: mixed hits, kind counts and supersede titles.

use super::records::first_path;
use super::search::snippet;
use super::{MemoryService, lookup_project};
use crate::AppResult;
use kas_domain::{
    ChunkSource, MemoryQuery, MemoryRecord, MemoryRecordId, ProjectId, SearchHit, SearchKind,
    SearchMode,
};

/// Default UI hit limit when the client omits `limit`.
const DEFAULT_UI_LIMIT: usize = 50;
/// Maximum UI hit limit.
const MAX_UI_LIMIT: usize = 100;
/// Unfiltered window used for chip counts.
const COUNT_WINDOW: usize = 100;

/// One UI search or browse hit.
#[derive(Debug, Clone, PartialEq)]
pub struct MemoryHitView {
    /// Search kind.
    pub kind: SearchKind,
    /// Authored record id; absent for symbols and summaries.
    pub record_id: Option<MemoryRecordId>,
    /// Hit title.
    pub title: String,
    /// Snippet.
    pub snippet: String,
    /// Repo-relative path, if any.
    pub path: Option<String>,
    /// Fused score; absent when browsing.
    pub score: Option<f64>,
    /// Title of the record this hit superseded, if any.
    pub supersedes_title: Option<String>,
}

/// Ranked UI hits, mode and chip counts.
#[derive(Debug, Clone, PartialEq)]
pub struct MemorySearchPage {
    /// Hybrid or keyword-only.
    pub mode: SearchMode,
    /// Hits after the kind filter.
    pub hits: Vec<MemoryHitView>,
    /// Counts over all kinds for the same query, including zeros.
    pub counts: Vec<(SearchKind, u32)>,
}

impl MemoryService {
    /// Searches project memory, or browses live records when `query` is blank.
    ///
    /// `limit` defaults to 50 and is capped at 100. Counts cover every kind for the same query
    /// so chips stay stable while one kind is selected.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] for an unknown project, or port failures.
    pub async fn search_ui(
        &self,
        project: ProjectId,
        query: String,
        kinds: Vec<SearchKind>,
        limit: Option<u32>,
    ) -> AppResult<MemorySearchPage> {
        lookup_project(&self.deps, project).await?;
        let cap = ui_limit(limit);
        if query.trim().is_empty() {
            return self.browse_page(project, &kinds, cap).await;
        }
        self.query_page(project, query, kinds, cap).await
    }

    async fn browse_page(
        &self,
        project: ProjectId,
        kinds: &[SearchKind],
        cap: usize,
    ) -> AppResult<MemorySearchPage> {
        let all = self.browse(project, &[], usize::MAX).await?;
        let counts = record_counts(&all);
        let hits = self.browse(project, kinds, cap).await?;
        Ok(MemorySearchPage {
            mode: SearchMode::KeywordOnly,
            hits: self.record_hits(project, &hits, None).await?,
            counts,
        })
    }

    async fn query_page(
        &self,
        project: ProjectId,
        query: String,
        kinds: Vec<SearchKind>,
        cap: usize,
    ) -> AppResult<MemorySearchPage> {
        let unfiltered = MemoryQuery {
            text: query.clone(),
            kinds: Vec::new(),
            path: None,
            repo: None,
            limit: COUNT_WINDOW,
        };
        let (all_hits, mode) = self.ranked_hits(project, unfiltered, COUNT_WINDOW).await?;
        let counts = hit_counts(&all_hits);
        let hits = if kinds.is_empty() {
            all_hits.into_iter().take(cap).collect()
        } else {
            let filtered = MemoryQuery {
                text: query,
                kinds,
                path: None,
                repo: None,
                limit: cap,
            };
            self.ranked_hits(project, filtered, cap).await?.0
        };
        Ok(MemorySearchPage {
            mode,
            hits: self.search_hits(project, hits).await?,
            counts,
        })
    }

    async fn search_hits(
        &self,
        project: ProjectId,
        hits: Vec<SearchHit>,
    ) -> AppResult<Vec<MemoryHitView>> {
        let mut views = Vec::with_capacity(hits.len());
        for hit in hits {
            views.push(self.search_hit(project, hit).await?);
        }
        Ok(views)
    }

    async fn search_hit(&self, project: ProjectId, hit: SearchHit) -> AppResult<MemoryHitView> {
        let (record_id, supersedes_title) = match hit.source {
            ChunkSource::Record(id) => {
                let title = self.supersedes_title(project, id).await?;
                (Some(id), title)
            }
            ChunkSource::Symbol { .. } | ChunkSource::Summary { .. } | ChunkSource::Plan(_) => {
                (None, None)
            }
        };
        Ok(MemoryHitView {
            kind: hit.kind,
            record_id,
            title: hit.title,
            snippet: hit.snippet,
            path: hit.path,
            score: Some(hit.score),
            supersedes_title,
        })
    }

    async fn record_hits(
        &self,
        project: ProjectId,
        records: &[MemoryRecord],
        score: Option<f64>,
    ) -> AppResult<Vec<MemoryHitView>> {
        let mut hits = Vec::with_capacity(records.len());
        for record in records {
            hits.push(MemoryHitView {
                kind: SearchKind::from(record.kind()),
                record_id: Some(record.id()),
                title: record.title().to_owned(),
                snippet: snippet(record.body()),
                path: first_path(record),
                score,
                supersedes_title: self.predecessor_title(project, record).await?,
            });
        }
        Ok(hits)
    }

    async fn supersedes_title(
        &self,
        project: ProjectId,
        id: MemoryRecordId,
    ) -> AppResult<Option<String>> {
        let record = self.load_owned_record(project, id).await?;
        self.predecessor_title(project, &record).await
    }

    async fn predecessor_title(
        &self,
        project: ProjectId,
        record: &MemoryRecord,
    ) -> AppResult<Option<String>> {
        let Some(previous) = record.supersedes() else {
            return Ok(None);
        };
        match self.load_owned_record(project, previous).await {
            Ok(old) => Ok(Some(old.title().to_owned())),
            Err(crate::AppError::NotFound { .. }) => Ok(None),
            Err(err) => Err(err),
        }
    }
}

fn ui_limit(limit: Option<u32>) -> usize {
    let raw = limit.map_or(DEFAULT_UI_LIMIT, |value| {
        usize::try_from(value).unwrap_or(MAX_UI_LIMIT)
    });
    raw.clamp(1, MAX_UI_LIMIT)
}

fn record_counts(records: &[MemoryRecord]) -> Vec<(SearchKind, u32)> {
    let mut counts = empty_counts();
    for record in records {
        bump(&mut counts, SearchKind::from(record.kind()));
    }
    counts
}

fn hit_counts(hits: &[SearchHit]) -> Vec<(SearchKind, u32)> {
    let mut counts = empty_counts();
    for hit in hits {
        bump(&mut counts, hit.kind);
    }
    counts
}

fn empty_counts() -> Vec<(SearchKind, u32)> {
    SearchKind::all()
        .into_iter()
        .map(|kind| (kind, 0))
        .collect()
}

fn bump(counts: &mut [(SearchKind, u32)], kind: SearchKind) {
    if let Some((_, count)) = counts.iter_mut().find(|(item, _)| *item == kind) {
        *count = count.saturating_add(1);
    }
}
