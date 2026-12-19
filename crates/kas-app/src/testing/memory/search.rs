//! In-memory [`SearchIndex`](crate::ports::SearchIndex).

use crate::AppResult;
use crate::ports::{EmbedModel, SearchIndex};
use crate::testing::util::lock;
use kas_domain::{Chunk, ProjectId, SearchKind};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

#[derive(Default)]
struct ProjectIndex {
    chunks: HashMap<String, Chunk>,
    vectors: HashMap<(String, String), Vec<f32>>,
}

/// In-memory keyword + cosine search index.
#[derive(Default)]
pub struct InMemorySearchIndex {
    projects: Mutex<HashMap<ProjectId, ProjectIndex>>,
}

impl InMemorySearchIndex {
    /// Empty search index.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl SearchIndex for InMemorySearchIndex {
    async fn upsert_chunks(&self, project: ProjectId, chunks: &[Chunk]) -> AppResult<()> {
        let mut projects = lock(&self.projects);
        let index = projects.entry(project).or_default();
        for chunk in chunks {
            index.chunks.insert(chunk.key.clone(), chunk.clone());
        }
        Ok(())
    }

    async fn remove_chunks(&self, project: ProjectId, keys: &[String]) -> AppResult<()> {
        let mut projects = lock(&self.projects);
        let Some(index) = projects.get_mut(&project) else {
            return Ok(());
        };
        for key in keys {
            index.chunks.remove(key);
            index.vectors.retain(|(_, chunk_key), _| chunk_key != key);
        }
        Ok(())
    }

    async fn keyword(
        &self,
        project: ProjectId,
        query: &str,
        kinds: &[SearchKind],
        limit: usize,
    ) -> AppResult<Vec<String>> {
        let projects = lock(&self.projects);
        let Some(index) = projects.get(&project) else {
            return Ok(Vec::new());
        };
        let words = query_words(query);
        let mut scored: Vec<(u32, String)> = index
            .chunks
            .values()
            .filter(|chunk| kind_ok(chunk.kind, kinds))
            .filter_map(|chunk| {
                let score = word_count(&chunk.title, &chunk.text, &words);
                (score > 0).then_some((score, chunk.key.clone()))
            })
            .collect();
        scored.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| left.1.cmp(&right.1)));
        Ok(scored.into_iter().take(limit).map(|(_, key)| key).collect())
    }

    async fn chunks(&self, project: ProjectId, keys: &[String]) -> AppResult<Vec<Chunk>> {
        let projects = lock(&self.projects);
        let Some(index) = projects.get(&project) else {
            return Ok(Vec::new());
        };
        Ok(keys
            .iter()
            .filter_map(|key| index.chunks.get(key).cloned())
            .collect())
    }

    async fn unembedded(
        &self,
        project: ProjectId,
        model: &EmbedModel,
        limit: usize,
    ) -> AppResult<Vec<Chunk>> {
        let projects = lock(&self.projects);
        let Some(index) = projects.get(&project) else {
            return Ok(Vec::new());
        };
        let mut missing: Vec<Chunk> = index
            .chunks
            .values()
            .filter(|chunk| {
                !index
                    .vectors
                    .contains_key(&(model.id.clone(), chunk.key.clone()))
            })
            .cloned()
            .collect();
        missing.sort_by(|left, right| left.key.cmp(&right.key));
        missing.truncate(limit);
        Ok(missing)
    }

    async fn store_vectors(
        &self,
        project: ProjectId,
        model: &EmbedModel,
        vectors: &[(String, Vec<f32>)],
    ) -> AppResult<()> {
        let mut projects = lock(&self.projects);
        let index = projects.entry(project).or_default();
        for (key, vector) in vectors {
            if index.chunks.contains_key(key) {
                index
                    .vectors
                    .insert((model.id.clone(), key.clone()), vector.clone());
            }
        }
        Ok(())
    }

    async fn nearest(
        &self,
        project: ProjectId,
        model: &EmbedModel,
        vector: &[f32],
        kinds: &[SearchKind],
        limit: usize,
    ) -> AppResult<Vec<String>> {
        let projects = lock(&self.projects);
        let Some(index) = projects.get(&project) else {
            return Ok(Vec::new());
        };
        let mut scored: Vec<(f64, String)> = index
            .chunks
            .values()
            .filter(|chunk| kind_ok(chunk.kind, kinds))
            .filter_map(|chunk| {
                index
                    .vectors
                    .get(&(model.id.clone(), chunk.key.clone()))
                    .map(|stored| (cosine(stored, vector), chunk.key.clone()))
            })
            .collect();
        scored.sort_by(|left, right| {
            right
                .0
                .partial_cmp(&left.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| left.1.cmp(&right.1))
        });
        Ok(scored.into_iter().take(limit).map(|(_, key)| key).collect())
    }

    async fn coverage(&self, project: ProjectId, model: &EmbedModel) -> AppResult<(u64, u64)> {
        let projects = lock(&self.projects);
        let Some(index) = projects.get(&project) else {
            return Ok((0, 0));
        };
        let total = u64::try_from(index.chunks.len()).unwrap_or(u64::MAX);
        let embedded = index
            .chunks
            .keys()
            .filter(|key| {
                index
                    .vectors
                    .contains_key(&(model.id.clone(), (*key).clone()))
            })
            .count();
        Ok((u64::try_from(embedded).unwrap_or(u64::MAX), total))
    }
}

fn kind_ok(kind: SearchKind, kinds: &[SearchKind]) -> bool {
    kinds.is_empty() || kinds.contains(&kind)
}

fn query_words(query: &str) -> Vec<String> {
    query
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn word_count(title: &str, text: &str, words: &[String]) -> u32 {
    if words.is_empty() {
        return 0;
    }
    let hay = format!("{title} {text}").to_lowercase();
    let tokens: HashSet<&str> = hay
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let mut score = 0;
    for word in words {
        if tokens.contains(word.as_str()) {
            score += 1;
        }
        score += u32::try_from(hay.matches(word.as_str()).count()).unwrap_or(0);
    }
    score
}

fn cosine(left: &[f32], right: &[f32]) -> f64 {
    if left.len() != right.len() || left.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0_f64;
    let mut left_norm = 0.0_f64;
    let mut right_norm = 0.0_f64;
    for (a, b) in left.iter().zip(right.iter()) {
        let a = f64::from(*a);
        let b = f64::from(*b);
        dot += a * b;
        left_norm += a * a;
        right_norm += b * b;
    }
    let denom = left_norm.sqrt() * right_norm.sqrt();
    if denom == 0.0 { 0.0 } else { dot / denom }
}
