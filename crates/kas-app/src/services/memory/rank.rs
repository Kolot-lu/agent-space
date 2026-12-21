//! Reciprocal Rank Fusion and query boosts for memory search.

use kas_domain::{MemoryQuery, RecordStatus};
use std::collections::HashMap;
use time::{Duration, OffsetDateTime};

/// RRF constant; rank is 1-based, score contribution `1 / (k + rank)`.
pub const RRF_K: f64 = 60.0;

const PATH_BOOST: f64 = 1.5;
const TAG_BOOST: f64 = 1.2;
const RECENCY_BOOST: f64 = 1.1;
const RECENCY_DAYS: i64 = 14;

/// Record fields needed to boost and filter a scored chunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordMeta {
    /// Record status; only [`RecordStatus::Active`] is live.
    pub status: RecordStatus,
    /// Record tags.
    pub tags: Vec<String>,
    /// Creation time used for the recency boost.
    pub created_at: OffsetDateTime,
}

/// One search candidate after fusion, before the final hit list.
#[derive(Debug, Clone, PartialEq)]
pub struct ScoredChunk {
    /// Indexed chunk.
    pub chunk: kas_domain::Chunk,
    /// Combined score.
    pub score: f64,
    /// Record metadata when the chunk came from a record.
    pub record: Option<RecordMeta>,
}

/// Merges ranked key lists with Reciprocal Rank Fusion.
///
/// Score of a key is `Σ 1 / (k + rank)` over lists that contain it (`rank` from 1).
/// Output is sorted by score descending; ties keep first-seen order.
#[must_use]
pub fn rrf_merge(lists: &[Vec<String>], k: f64) -> Vec<(String, f64)> {
    let mut scores: HashMap<String, f64> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for list in lists {
        for (index, key) in list.iter().enumerate() {
            let rank = f64::from(u32::try_from(index).unwrap_or(u32::MAX).saturating_add(1));
            let add = 1.0 / (k + rank);
            if let Some(score) = scores.get_mut(key) {
                *score += add;
            } else {
                scores.insert(key.clone(), add);
                order.push(key.clone());
            }
        }
    }
    let mut merged: Vec<(String, f64)> = order
        .into_iter()
        .filter_map(|key| scores.get(&key).copied().map(|score| (key, score)))
        .collect();
    merged.sort_by(|left, right| {
        right
            .1
            .partial_cmp(&left.1)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    merged
}

/// Multiplies scores by path, tag and recency boosts. Does not re-sort.
pub fn apply_boosts(hits: &mut [ScoredChunk], query: &MemoryQuery, now: OffsetDateTime) {
    let words = query_words(&query.text);
    for hit in hits.iter_mut() {
        if path_matches(hit.chunk.path.as_deref(), query.path.as_deref()) {
            hit.score *= PATH_BOOST;
        }
        if let Some(record) = &hit.record {
            if record
                .tags
                .iter()
                .any(|tag| words.iter().any(|word| word == tag))
            {
                hit.score *= TAG_BOOST;
            }
            if now - record.created_at < Duration::days(RECENCY_DAYS) {
                hit.score *= RECENCY_BOOST;
            }
        }
    }
}

/// Drops chunks whose record is not [`RecordStatus::Active`]. Non-record chunks stay.
pub fn filter_live(hits: &mut Vec<ScoredChunk>) {
    hits.retain(|hit| match &hit.record {
        Some(record) => record.status == RecordStatus::Active,
        None => true,
    });
}

fn path_matches(hit_path: Option<&str>, query_path: Option<&str>) -> bool {
    match (hit_path, query_path) {
        (Some(hit), Some(prefix)) if !prefix.is_empty() => hit.starts_with(prefix),
        _ => false,
    }
}

fn query_words(text: &str) -> Vec<String> {
    text.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '-'))
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use kas_domain::{Chunk, ChunkSource, MemoryRecordId, SearchKind};
    use uuid::Uuid;

    fn keys(list: &[&str]) -> Vec<String> {
        list.iter().map(|key| (*key).to_owned()).collect()
    }

    fn close(left: f64, right: f64) {
        assert!((left - right).abs() < 1e-12, "{left} vs {right}");
    }

    #[test]
    fn rrf_merge_orders_by_summed_reciprocal_rank() {
        let merged = rrf_merge(&[keys(&["a", "b", "c"]), keys(&["c", "a", "d"])], RRF_K);
        let order: Vec<&str> = merged.iter().map(|(key, _)| key.as_str()).collect();
        assert_eq!(order, ["a", "c", "b", "d"]);
        close(merged[0].1, 1.0 / 61.0 + 1.0 / 62.0);
        close(merged[1].1, 1.0 / 63.0 + 1.0 / 61.0);
        close(merged[2].1, 1.0 / 62.0);
        close(merged[3].1, 1.0 / 63.0);
    }

    #[test]
    fn rrf_merge_single_and_empty() {
        let merged = rrf_merge(&[keys(&["a", "b", "c"])], RRF_K);
        let order: Vec<&str> = merged.iter().map(|(key, _)| key.as_str()).collect();
        assert_eq!(order, ["a", "b", "c"]);
        assert_eq!(rrf_merge(&[], RRF_K), Vec::<(String, f64)>::new());
        assert_eq!(
            rrf_merge(&[Vec::new(), Vec::new()], RRF_K),
            Vec::<(String, f64)>::new()
        );
    }

    fn chunk(key: &str, path: Option<&str>) -> Chunk {
        Chunk {
            key: key.into(),
            kind: SearchKind::Fact,
            source: ChunkSource::Record(MemoryRecordId::from_uuid(Uuid::nil())),
            path: path.map(str::to_owned),
            repo: None,
            title: key.into(),
            text: key.into(),
        }
    }

    fn scored(key: &str, path: Option<&str>, status: RecordStatus) -> ScoredChunk {
        ScoredChunk {
            chunk: chunk(key, path),
            score: 1.0,
            record: Some(RecordMeta {
                status,
                tags: vec!["core".into()],
                created_at: OffsetDateTime::UNIX_EPOCH,
            }),
        }
    }

    #[test]
    fn boost_prefers_query_path_and_drops_superseded() {
        let now = OffsetDateTime::UNIX_EPOCH + Duration::days(20);
        let mut hits = vec![
            scored("plain", Some("src/lib.rs"), RecordStatus::Active),
            scored(
                "under",
                Some("crates/kas-app/src/lib.rs"),
                RecordStatus::Active,
            ),
            scored("old", Some("src/old.rs"), RecordStatus::Superseded),
            scored("gone", Some("src/gone.rs"), RecordStatus::Retired),
        ];
        let mut query = MemoryQuery::new("plain under");
        query.path = Some("crates/kas-app".into());
        apply_boosts(&mut hits, &query, now);
        filter_live(&mut hits);
        hits.sort_by(|left, right| {
            right
                .score
                .partial_cmp(&left.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let order: Vec<&str> = hits.iter().map(|hit| hit.chunk.key.as_str()).collect();
        assert_eq!(order, ["under", "plain"]);
        assert!(hits.iter().all(|hit| hit.chunk.key != "old"));
        assert!(hits.iter().all(|hit| hit.chunk.key != "gone"));
    }
}
