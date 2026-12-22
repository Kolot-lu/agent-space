//! Repository path on a forge (`owner/name` or a GitLab namespace path).

use crate::DomainError;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

/// Validated forge repository path.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ForgeSlug(String);

impl ForgeSlug {
    /// Validates `owner/name` or a GitLab path with subgroups.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the path is empty, has fewer than two
    /// segments, or contains characters outside `[A-Za-z0-9._-]`.
    pub fn new(value: impl Into<String>) -> Result<Self, DomainError> {
        let value = value.into();
        validate_slug(&value)?;
        Ok(Self(value))
    }

    /// Parses a repository path from an https or ssh git remote URL.
    ///
    /// Accepts `https://host/owner/name.git`, `git@host:owner/name.git` and
    /// `ssh://git@host/owner/name.git`. GitLab subgroup paths are kept.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the URL is not a supported remote
    /// or the extracted path fails [`Self::new`].
    pub fn parse_remote(url: &str) -> Result<Self, DomainError> {
        let trimmed = url.trim();
        let path = remote_path(trimmed).ok_or(DomainError::Invalid {
            field: "remote",
            reason: "not an https or ssh git remote",
        })?;
        Self::new(strip_git_suffix(path))
    }

    /// Path string (`owner/name` or `group/sub/name`).
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Owner or top-level group.
    #[must_use]
    pub fn owner(&self) -> &str {
        self.0.split('/').next().unwrap_or(&self.0)
    }

    /// Last path segment (repository name).
    #[must_use]
    pub fn name(&self) -> &str {
        self.0.rsplit('/').next().unwrap_or(&self.0)
    }
}

impl Display for ForgeSlug {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for ForgeSlug {
    type Error = DomainError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<ForgeSlug> for String {
    fn from(value: ForgeSlug) -> Self {
        value.0
    }
}

fn validate_slug(value: &str) -> Result<(), DomainError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Invalid {
            field: "slug",
            reason: "must not be empty",
        });
    }
    if trimmed != value {
        return Err(DomainError::Invalid {
            field: "slug",
            reason: "must not have surrounding whitespace",
        });
    }
    let segments: Vec<&str> = value.split('/').collect();
    if segments.len() < 2 {
        return Err(DomainError::Invalid {
            field: "slug",
            reason: "must contain at least owner/name",
        });
    }
    for segment in segments {
        if !valid_segment(segment) {
            return Err(DomainError::Invalid {
                field: "slug",
                reason: "segment is empty or has invalid characters",
            });
        }
    }
    Ok(())
}

fn valid_segment(segment: &str) -> bool {
    !segment.is_empty()
        && segment
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
}

fn remote_path(url: &str) -> Option<&str> {
    if let Some(rest) = url.strip_prefix("https://") {
        return https_path(rest);
    }
    if let Some(rest) = url.strip_prefix("ssh://") {
        return https_path(rest);
    }
    scp_path(url)
}

fn https_path(rest: &str) -> Option<&str> {
    let rest = strip_userinfo(rest);
    let slash = rest.find('/')?;
    let path = rest.get(slash + 1..)?.trim_matches('/');
    if path.is_empty() { None } else { Some(path) }
}

fn scp_path(url: &str) -> Option<&str> {
    let (left, path) = url.split_once(':')?;
    if left.contains('/') || path.is_empty() || path.starts_with('/') {
        return None;
    }
    if !left.contains('@') {
        return None;
    }
    Some(path.trim_start_matches('/'))
}

fn strip_userinfo(rest: &str) -> &str {
    rest.split_once('@').map_or(rest, |(_, host)| host)
}

fn strip_git_suffix(path: &str) -> String {
    path.strip_suffix(".git").unwrap_or(path).to_owned()
}
