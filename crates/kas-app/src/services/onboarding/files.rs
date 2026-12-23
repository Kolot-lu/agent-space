//! File lookup over a project's primary repository, used by the composer `@` picker.

use super::service::OnboardingService;
use crate::AppResult;
use crate::services::lookup::load_project;
use kas_domain::ProjectId;

/// Results returned when the caller gives no limit.
const DEFAULT_LIMIT: usize = 50;
/// Hard cap on one lookup.
const MAX_LIMIT: usize = 200;

impl OnboardingService {
    /// Tracked files of the primary repository whose path matches `query`, best match first.
    ///
    /// An empty query lists files in path order. `limit` defaults to 50 and is capped at 200.
    ///
    /// # Errors
    /// Missing project or git failures from the repo files port.
    pub async fn search_files(
        &self,
        project: ProjectId,
        query: &str,
        limit: Option<usize>,
    ) -> AppResult<Vec<String>> {
        let loaded = load_project(&self.deps, project).await?;
        let Some(repo) = loaded.primary_repo().or_else(|| loaded.repos().first()) else {
            return Ok(Vec::new());
        };
        let tracked = self.files.tracked(repo.path()).await?;
        let limit = limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
        Ok(rank_paths(
            tracked.into_iter().map(|(path, _)| path),
            query,
            limit,
        ))
    }
}

/// Orders `paths` by how well they match `query` and keeps the first `limit`.
fn rank_paths(paths: impl Iterator<Item = String>, query: &str, limit: usize) -> Vec<String> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        let mut all: Vec<String> = paths.collect();
        all.sort();
        all.truncate(limit);
        return all;
    }
    let mut scored: Vec<(u8, usize, String)> = paths
        .filter_map(|path| score(&path, &needle).map(|rank| (rank, path.len(), path)))
        .collect();
    scored.sort();
    scored
        .into_iter()
        .take(limit)
        .map(|(_, _, path)| path)
        .collect()
}

/// Lower is better: file-name prefix, file-name substring, path substring, subsequence.
fn score(path: &str, needle: &str) -> Option<u8> {
    let lower = path.to_lowercase();
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    if name.starts_with(needle) {
        Some(0)
    } else if name.contains(needle) {
        Some(1)
    } else if lower.contains(needle) {
        Some(2)
    } else if is_subsequence(needle, &lower) {
        Some(3)
    } else {
        None
    }
}

fn is_subsequence(needle: &str, haystack: &str) -> bool {
    let mut chars = haystack.chars();
    needle.chars().all(|c| chars.any(|h| h == c))
}
