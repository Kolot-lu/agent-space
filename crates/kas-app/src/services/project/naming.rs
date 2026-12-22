//! Repo name slugification and deduplication for folder-based projects.

use crate::AppResult;
use kas_domain::RepoName;
use std::collections::HashSet;

/// Source string used to derive a [`RepoName`].
pub(super) enum RepoNameSeed<'a> {
    /// Folder name (project root or nested repo directory).
    Folder(&'a str),
}

/// Builds a unique slug within `used`, appending `-2`, `-3`, … on collision.
pub(super) fn unique_repo_name(
    seed: &RepoNameSeed<'_>,
    used: &mut HashSet<String>,
) -> AppResult<RepoName> {
    let base = match seed {
        RepoNameSeed::Folder(folder) => slugify(folder),
    };
    let mut candidate = base.clone();
    let mut suffix = 2u32;
    loop {
        if !used.contains(&candidate) {
            let name = RepoName::new(candidate.clone())?;
            used.insert(candidate);
            return Ok(name);
        }
        let suffix_text = format!("-{suffix}");
        let max_base = 32usize.saturating_sub(suffix_text.len()).max(1);
        let trimmed: String = base.chars().take(max_base).collect();
        candidate = format!("{trimmed}{suffix_text}");
        // Ensure the result still starts with a letter after truncation.
        if !candidate
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_lowercase)
        {
            candidate = format!("r{candidate}");
            candidate = candidate.chars().take(32).collect();
        }
        suffix = suffix.saturating_add(1);
    }
}

pub(super) fn slugify(raw: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in raw.chars() {
        let mapped = if ch.is_ascii_alphanumeric() {
            ch.to_ascii_lowercase()
        } else if ch == '-' || ch.is_whitespace() || ch == '_' {
            '-'
        } else {
            continue;
        };
        if mapped == '-' {
            if out.is_empty() || last_dash {
                continue;
            }
            out.push('-');
            last_dash = true;
        } else {
            out.push(mapped);
            last_dash = false;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        out.push_str("repo");
    }
    if !out.as_bytes()[0].is_ascii_lowercase() {
        out.insert(0, 'r');
    }
    out.chars().take(32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugify_basic() {
        assert_eq!(slugify("My App"), "my-app");
        assert_eq!(slugify("backend"), "backend");
        assert_eq!(slugify("123"), "r123");
        assert_eq!(slugify("@@@"), "repo");
    }

    #[test]
    fn dedup_suffixes() {
        let mut used = HashSet::new();
        let first = unique_repo_name(&RepoNameSeed::Folder("api"), &mut used).unwrap();
        let second = unique_repo_name(&RepoNameSeed::Folder("api"), &mut used).unwrap();
        assert_eq!(first.as_str(), "api");
        assert_eq!(second.as_str(), "api-2");
    }
}
