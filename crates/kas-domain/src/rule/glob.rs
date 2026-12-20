//! Validated file-glob pattern and matcher for rule scopes.

use crate::DomainError;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

const GLOB_MAX_CHARS: usize = 200;

/// Repo-relative glob used by [`super::RuleScope::Glob`].
///
/// Syntax is anchored at the repo root: `*` is any run of characters except `/`,
/// `?` is one character except `/`, and `**` as a whole segment is zero or more
/// segments. A pattern ending in `/` matches everything under that folder.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RuleGlob(String);

impl RuleGlob {
    /// Validates and wraps a glob pattern.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the pattern is empty, longer than
    /// 200 characters, not repo-relative, contains `..`, or uses `{` / `[`.
    pub fn new(pattern: &str) -> Result<Self, DomainError> {
        validate_glob(pattern)?;
        Ok(Self(pattern.to_owned()))
    }

    /// Pattern text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// True when `path` (repo-relative, `/` separators) matches this pattern.
    #[must_use]
    pub fn matches(&self, path: &str) -> bool {
        glob_matches(&self.0, path)
    }
}

impl Display for RuleGlob {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for RuleGlob {
    type Error = DomainError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(&value)
    }
}

impl From<RuleGlob> for String {
    fn from(value: RuleGlob) -> Self {
        value.0
    }
}

fn validate_glob(pattern: &str) -> Result<(), DomainError> {
    let len = pattern.chars().count();
    if len == 0 {
        return Err(invalid_glob("must not be empty"));
    }
    if len > GLOB_MAX_CHARS {
        return Err(invalid_glob("must be at most 200 characters"));
    }
    if pattern.starts_with('/') || pattern.contains('\\') {
        return Err(invalid_glob(
            "must be a repo-relative path with `/` separators",
        ));
    }
    if pattern.contains('{') || pattern.contains('[') {
        return Err(invalid_glob("must not use `{` or `[`"));
    }
    if has_bad_component(pattern) {
        return Err(invalid_glob(
            "must not contain empty, `.` or `..` components",
        ));
    }
    Ok(())
}

fn has_bad_component(pattern: &str) -> bool {
    let body = pattern.strip_suffix('/').unwrap_or(pattern);
    if body.is_empty() {
        return true;
    }
    body.split('/')
        .any(|part| part.is_empty() || part == "." || part == "..")
}

fn invalid_glob(reason: &'static str) -> DomainError {
    DomainError::Invalid {
        field: "glob",
        reason,
    }
}

fn glob_matches(pattern: &str, path: &str) -> bool {
    if path.is_empty() || path.starts_with('/') || path.contains('\\') {
        return false;
    }
    let folder = pattern.ends_with('/');
    let body = pattern.strip_suffix('/').unwrap_or(pattern);
    let pat: Vec<&str> = body.split('/').collect();
    let parts: Vec<&str> = path.split('/').collect();
    if parts
        .iter()
        .any(|part| part.is_empty() || *part == "." || *part == "..")
    {
        return false;
    }
    if folder {
        folder_matches(&pat, &parts)
    } else {
        segs_match(&pat, &parts)
    }
}

fn folder_matches(pat: &[&str], path: &[&str]) -> bool {
    (1..path.len()).any(|end| segs_match(pat, &path[..end]))
}

fn segs_match(pat: &[&str], path: &[&str]) -> bool {
    match pat {
        [] => path.is_empty(),
        [first, rest @ ..] if *first == "**" => {
            (0..=path.len()).any(|skip| segs_match(rest, &path[skip..]))
        }
        [first, rest @ ..] => path
            .first()
            .is_some_and(|seg| segment_match(first, seg) && segs_match(rest, &path[1..])),
    }
}

fn segment_match(pat: &str, text: &str) -> bool {
    match_from(
        &pat.chars().collect::<Vec<_>>(),
        &text.chars().collect::<Vec<_>>(),
    )
}

fn match_from(pat: &[char], text: &[char]) -> bool {
    match (pat, text) {
        ([], []) => true,
        (['*', rest @ ..], _) => {
            match_from(rest, text) || (!text.is_empty() && match_from(pat, &text[1..]))
        }
        (['?', rest @ ..], [_ch, tail @ ..]) => match_from(rest, tail),
        ([want, rest @ ..], [got, tail @ ..]) if want == got => match_from(rest, tail),
        _ => false,
    }
}
