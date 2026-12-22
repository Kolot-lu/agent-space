//! [`RepoCloner`](kas_app::ports::RepoCloner): `git clone` without prompts or credentials.

use super::cmd::git_raw;
use kas_app::ports::RepoCloner;
use kas_app::{AppError, AppResult};
use std::ffi::OsStr;
use std::path::Path;

/// Transports a clone may use (no `ext::`).
const ALLOWED_PROTOCOLS: &str = "https:http:ssh:git:file";

/// Clones repositories with the local `git` binary.
#[derive(Debug, Default, Clone, Copy)]
pub struct GitRepoCloner;

impl GitRepoCloner {
    /// Creates a cloner.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl RepoCloner for GitRepoCloner {
    async fn clone_repo(&self, url: &str, into: &Path) -> AppResult<()> {
        check_url(url)?;
        check_target(into)?;
        let parent = into
            .parent()
            .ok_or_else(|| AppError::Validation("clone target has no parent folder".to_owned()))?;
        std::fs::create_dir_all(parent)
            .map_err(|err| AppError::Runtime(format!("create {}: {err}", parent.display())))?;
        let target = into.to_string_lossy();
        let env: [(&str, &OsStr); 2] = [
            ("GIT_TERMINAL_PROMPT", OsStr::new("0")),
            ("GIT_ALLOW_PROTOCOL", OsStr::new(ALLOWED_PROTOCOLS)),
        ];
        let out = git_raw(parent, &["clone", "--quiet", "--", url, &target], &env).await?;
        if out.status_success {
            Ok(())
        } else {
            Err(AppError::Runtime(format!(
                "git clone of {} failed: {}",
                redact(url),
                out.stderr.trim()
            )))
        }
    }
}

/// Credentials never travel in the URL, and options never pass as a URL.
fn check_url(url: &str) -> AppResult<()> {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') || trimmed.contains(char::is_whitespace) {
        return Err(AppError::Validation(
            "not a usable repository URL".to_owned(),
        ));
    }
    if let Some((_, rest)) = trimmed.split_once("://") {
        let authority = rest.split('/').next().unwrap_or_default();
        let has_secret = authority
            .split_once('@')
            .is_some_and(|(user, _)| user.contains(':'));
        if has_secret {
            return Err(AppError::Validation(
                "the URL carries credentials; use a plain URL and your git credential helper"
                    .to_owned(),
            ));
        }
    }
    Ok(())
}

fn check_target(into: &Path) -> AppResult<()> {
    if !into.is_absolute() {
        return Err(AppError::Validation(
            "the clone folder must be an absolute path".to_owned(),
        ));
    }
    let occupied = std::fs::read_dir(into).is_ok_and(|mut entries| entries.next().is_some());
    if occupied || (into.exists() && !into.is_dir()) {
        return Err(AppError::Validation(format!(
            "{} exists and is not empty",
            into.display()
        )));
    }
    Ok(())
}

fn redact(url: &str) -> String {
    match url.split_once("://") {
        Some((scheme, rest)) => match rest.split_once('@') {
            Some((_, host)) => format!("{scheme}://{host}"),
            None => url.to_owned(),
        },
        None => url.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_with_credentials_or_options_are_refused() {
        assert!(check_url("https://user:token@example.com/a.git").is_err());
        assert!(check_url("--upload-pack=x").is_err());
        assert!(check_url("").is_err());
        assert!(check_url("https://example.com/a.git").is_ok());
        assert!(check_url("git@example.com:team/a.git").is_ok());
    }

    #[test]
    fn urls_are_redacted_in_messages() {
        assert_eq!(redact("https://a@example.com/x"), "https://example.com/x");
    }
}
