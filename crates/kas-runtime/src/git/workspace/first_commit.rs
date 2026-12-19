//! First-commit helper for empty repositories.

use crate::RuntimeError;
use crate::git::cmd::git_with_env;
use kas_app::{AppError, AppResult};
use std::ffi::OsStr;
use std::path::Path;

pub(super) async fn create_first_commit_inner(
    repo: &Path,
    extra_env: &[(&str, &OsStr)],
) -> AppResult<()> {
    ensure_git_work_tree(repo).map_err(AppError::from)?;
    if git_with_env(repo, &["rev-parse", "--verify", "HEAD"], extra_env)
        .await
        .is_ok()
    {
        return Err(AppError::Validation(
            "repository already has commits".into(),
        ));
    }
    super::super::helpers::ensure_identity(repo, extra_env).await?;
    git_with_env(repo, &["add", "-A"], extra_env)
        .await
        .map_err(AppError::from)?;
    git_with_env(repo, &["commit", "-m", "Initial commit"], extra_env)
        .await
        .map_err(AppError::from)?;
    Ok(())
}

pub(super) fn ensure_git_work_tree(repo: &Path) -> Result<(), RuntimeError> {
    if !repo.join(".git").exists() {
        return Err(RuntimeError::message(format!(
            "not a git work tree: {}",
            repo.display()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::create_first_commit_inner;
    use kas_app::AppError;
    use std::ffi::OsStr;
    use std::process::Command;
    use tempfile::tempdir;

    #[tokio::test]
    async fn create_first_commit_requires_identity() {
        let home = tempdir().expect("home");
        let repo_dir = tempdir().expect("repo");
        let init = Command::new("git")
            .args(["init", "-b", "main"])
            .current_dir(repo_dir.path())
            .env("HOME", home.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .status()
            .expect("git init");
        assert!(init.success());
        std::fs::write(repo_dir.path().join("file.txt"), "x\n").expect("write");
        let env = [
            ("HOME", home.path().as_os_str()),
            ("GIT_CONFIG_GLOBAL", OsStr::new("/dev/null")),
            ("GIT_CONFIG_NOSYSTEM", OsStr::new("1")),
        ];
        let err = create_first_commit_inner(repo_dir.path(), &env)
            .await
            .expect_err("no identity");
        assert!(matches!(
            err,
            AppError::Validation(msg) if msg.contains("user.name")
        ));
    }
}
