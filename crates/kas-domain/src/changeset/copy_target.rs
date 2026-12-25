//! Validation of repo-relative copy targets.

use crate::DomainError;
use std::path::{Component, Path};

/// True when `target` is a non-empty relative path with no `..`, root or drive prefix.
///
/// Checks both `/` and `\` so a Windows path is refused on every OS.
#[must_use]
pub fn is_repo_relative_target(target: &Path) -> bool {
    validate_copy_target(target).is_ok()
}

pub(crate) fn validate_copy_target(target: &Path) -> Result<(), DomainError> {
    let text = target.to_string_lossy();
    if text.is_empty() {
        return Err(invalid_target("must not be empty"));
    }
    if looks_absolute_or_prefixed(&text) {
        return Err(invalid_target("must be relative to the repo"));
    }
    if text.split(['/', '\\']).any(|part| part == "..") {
        return Err(invalid_target("must not contain `..`"));
    }
    if target.components().any(|part| {
        matches!(
            part,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return Err(invalid_target("must be relative to the repo"));
    }
    if target_parts(&text).any(|part| part.eq_ignore_ascii_case(".git")) {
        return Err(invalid_target("must not contain `.git`"));
    }
    Ok(())
}

/// Repo-relative path of a PNG or JPEG file that can become the project icon.
pub(crate) fn validate_icon_source(path: &Path) -> Result<(), DomainError> {
    validate_copy_target(path).map_err(|_| invalid_icon("must be a path inside the repo"))?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    if crate::IconFormat::from_file_name(name).is_some_and(crate::IconFormat::usable) {
        Ok(())
    } else {
        Err(invalid_icon("must be a .png, .jpg or .jpeg file"))
    }
}

pub(crate) fn target_has_hidden_component(target: &Path) -> bool {
    target_parts(&target.to_string_lossy()).any(|part| part.starts_with('.'))
}

fn target_parts(text: &str) -> impl Iterator<Item = &str> {
    text.split(['/', '\\'])
        .filter(|part| !part.is_empty() && *part != ".")
}

fn looks_absolute_or_prefixed(text: &str) -> bool {
    if text.starts_with('/') || text.starts_with('\\') {
        return true;
    }
    let bytes = text.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn invalid_target(reason: &'static str) -> DomainError {
    DomainError::Invalid {
        field: "target",
        reason,
    }
}

fn invalid_icon(reason: &'static str) -> DomainError {
    DomainError::Invalid {
        field: "relative",
        reason,
    }
}
