//! Validation helpers for authored memory records.

use super::record::RecordLink;
use crate::DomainError;

const TITLE_MAX_CHARS: usize = 120;
const BODY_MAX_CHARS: usize = 4000;
const TAG_MAX_COUNT: usize = 12;
const TAG_MAX_CHARS: usize = 32;
const LINK_MAX_COUNT: usize = 20;

pub(super) fn normalize_title(title: &str) -> Result<String, DomainError> {
    let title = title.trim().to_owned();
    let len = title.chars().count();
    if len == 0 {
        return Err(DomainError::Invalid {
            field: "title",
            reason: "must not be empty",
        });
    }
    if len > TITLE_MAX_CHARS {
        return Err(DomainError::Invalid {
            field: "title",
            reason: "must be at most 120 characters",
        });
    }
    Ok(title)
}

pub(super) fn validate_body(body: &str) -> Result<(), DomainError> {
    let len = body.chars().count();
    if len == 0 {
        return Err(DomainError::Invalid {
            field: "body",
            reason: "must not be empty",
        });
    }
    if len > BODY_MAX_CHARS {
        return Err(DomainError::Invalid {
            field: "body",
            reason: "must be at most 4000 characters",
        });
    }
    Ok(())
}

pub(super) fn normalize_tags(tags: Vec<String>) -> Result<Vec<String>, DomainError> {
    if tags.len() > TAG_MAX_COUNT {
        return Err(DomainError::Invalid {
            field: "tags",
            reason: "must have at most 12 tags",
        });
    }
    let mut normalized = Vec::with_capacity(tags.len());
    for tag in tags {
        let tag = tag.to_ascii_lowercase();
        let len = tag.chars().count();
        if len == 0 || len > TAG_MAX_CHARS {
            return Err(DomainError::Invalid {
                field: "tags",
                reason: "each tag must be 1..=32 characters",
            });
        }
        if !tag
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        {
            return Err(DomainError::Invalid {
                field: "tags",
                reason: "each tag must match [a-z0-9-]",
            });
        }
        normalized.push(tag);
    }
    Ok(normalized)
}

pub(super) fn validate_links(links: &[RecordLink]) -> Result<(), DomainError> {
    if links.len() > LINK_MAX_COUNT {
        return Err(DomainError::Invalid {
            field: "links",
            reason: "must have at most 20 links",
        });
    }
    for link in links {
        if let RecordLink::Path(path) = link {
            validate_repo_path(path)?;
        }
    }
    Ok(())
}

/// Repo-relative path: `/` separators, never absolute, never containing `..`.
pub(super) fn validate_repo_path(path: &str) -> Result<(), DomainError> {
    if path.is_empty() {
        return Err(DomainError::Invalid {
            field: "path",
            reason: "must not be empty",
        });
    }
    if path.starts_with('/') || path.contains('\\') || path.contains("..") {
        return Err(DomainError::Invalid {
            field: "path",
            reason: "must be a repo-relative path with '/' separators",
        });
    }
    if path.contains('\0') {
        return Err(DomainError::Invalid {
            field: "path",
            reason: "must not contain NUL",
        });
    }
    Ok(())
}
