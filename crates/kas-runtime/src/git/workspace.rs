//! [`kas_app::Workspace`] adapter backed by `git worktree`.

use super::cmd::{git, git_with_env};
use crate::RuntimeError;
use kas_app::{
    AppError, AppResult, BranchReview, Checkpoint, CheckpointList, FileChange, MergeOutcome,
    Workspace, WorktreeRemoval,
};
use kas_domain::{AgentName, ProjectId};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// Creates and removes agent worktrees under a configurable base directory.
///
/// Layout: `{base}/{project_id}/{agent_name}/{repo_name}`.
pub struct GitWorkspace {
    base: PathBuf,
}

impl GitWorkspace {
    /// Builds a workspace root at `base`, creating the directory if needed.
    ///
    /// # Errors
    /// Returns [`RuntimeError`] when `base` cannot be created.
    pub fn new(base: PathBuf) -> Result<Self, RuntimeError> {
        std::fs::create_dir_all(&base).map_err(|source| {
            RuntimeError::io(format!("create workspace base {}", base.display()), source)
        })?;
        Ok(Self { base })
    }

    fn worktree_path(
        &self,
        project: ProjectId,
        agent: &AgentName,
        repo: &Path,
    ) -> Result<PathBuf, RuntimeError> {
        let repo_name = repo.file_name().ok_or_else(|| {
            RuntimeError::message(format!("repo path has no name: {}", repo.display()))
        })?;
        Ok(self
            .base
            .join(project.to_string())
            .join(agent.as_str())
            .join(repo_name))
    }
}

#[async_trait::async_trait]
impl Workspace for GitWorkspace {
    async fn create_worktree(
        &self,
        project: ProjectId,
        agent: &AgentName,
        repo: &Path,
    ) -> AppResult<PathBuf> {
        match create_worktree_inner(self, project, agent, repo).await {
            Ok(path) => Ok(path),
            Err(err) => Err(map_create_worktree_error(err)),
        }
    }

    async fn remove_worktree(&self, worktree: &Path) -> AppResult<WorktreeRemoval> {
        if !tokio::fs::try_exists(worktree).await.unwrap_or(false) {
            return Ok(WorktreeRemoval::Removed);
        }
        ensure_under_base(&self.base, worktree).await?;
        remove_worktree_inner(worktree, &[]).await
    }

    async fn create_first_commit(&self, repo: &Path) -> AppResult<()> {
        create_first_commit_inner(repo, &[]).await
    }

    async fn branch_review(
        &self,
        repo: &Path,
        worktree: &Path,
        target: &str,
    ) -> AppResult<BranchReview> {
        super::review::branch_review(repo, worktree, target).await
    }

    async fn merge_branch(
        &self,
        repo: &Path,
        worktree: &Path,
        target: &str,
        message: &str,
    ) -> AppResult<MergeOutcome> {
        super::merge::merge_branch(repo, worktree, target, message).await
    }

    async fn create_checkpoint(
        &self,
        worktree: &Path,
        task: &str,
        label: &str,
    ) -> AppResult<Checkpoint> {
        super::checkpoint::create_checkpoint(worktree, task, label).await
    }

    async fn list_checkpoints(&self, worktree: &Path, task: &str) -> AppResult<CheckpointList> {
        super::checkpoint::list_checkpoints(worktree, task).await
    }

    async fn checkpoint_diff(
        &self,
        worktree: &Path,
        task: &str,
        number: u32,
    ) -> AppResult<Vec<FileChange>> {
        super::checkpoint::checkpoint_diff(worktree, task, number).await
    }

    async fn restore_checkpoint(&self, worktree: &Path, task: &str, number: u32) -> AppResult<()> {
        super::checkpoint::restore_checkpoint(worktree, task, number).await
    }

    async fn checkpoint_tasks(&self, repo: &Path) -> AppResult<Vec<(String, i64)>> {
        super::checkpoint::checkpoint_tasks(repo).await
    }

    async fn delete_checkpoints(
        &self,
        repo: &Path,
        task: &str,
        keep_newest: u32,
    ) -> AppResult<u32> {
        super::checkpoint::delete_checkpoints(repo, task, keep_newest).await
    }
}

async fn create_first_commit_inner(repo: &Path, extra_env: &[(&str, &OsStr)]) -> AppResult<()> {
    ensure_git_work_tree(repo).map_err(AppError::from)?;
    if git_with_env(repo, &["rev-parse", "--verify", "HEAD"], extra_env)
        .await
        .is_ok()
    {
        return Err(AppError::Validation(
            "repository already has commits".into(),
        ));
    }
    super::helpers::ensure_identity(repo, extra_env).await?;
    git_with_env(repo, &["add", "-A"], extra_env)
        .await
        .map_err(AppError::from)?;
    git_with_env(repo, &["commit", "-m", "Initial commit"], extra_env)
        .await
        .map_err(AppError::from)?;
    Ok(())
}

async fn create_worktree_inner(
    workspace: &GitWorkspace,
    project: ProjectId,
    agent: &AgentName,
    repo: &Path,
) -> Result<PathBuf, RuntimeError> {
    ensure_git_work_tree(repo)?;
    let path = workspace.worktree_path(project, agent, repo)?;
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|source| RuntimeError::io(format!("create {}", parent.display()), source))?;
    }
    let branch = worktree_branch_name(project, agent);
    let path_str = path.to_string_lossy();

    // Drop a stale registration / leftover directory so add can succeed.
    let _ = git(repo, &["worktree", "remove", "--force", path_str.as_ref()]).await;
    if path.exists() {
        let _ = tokio::fs::remove_dir_all(&path).await;
    }
    let _ = git(repo, &["worktree", "prune"]).await;

    if branch_exists(repo, &branch).await {
        if let Some(other) = branch_checkout_path(repo, &branch).await {
            return Err(RuntimeError::message(format!(
                "branch `{branch}` is already checked out at {}",
                other.display()
            )));
        }
        git(
            repo,
            &["worktree", "add", path_str.as_ref(), branch.as_str()],
        )
        .await?;
    } else {
        git(
            repo,
            &[
                "worktree",
                "add",
                "-b",
                branch.as_str(),
                path_str.as_ref(),
                "HEAD",
            ],
        )
        .await?;
    }
    Ok(path)
}

/// Stable short id: first 8 hex chars of the project UUID (no hyphens).
fn project_short_id(project: ProjectId) -> String {
    project
        .as_uuid()
        .as_simple()
        .to_string()
        .chars()
        .take(8)
        .collect()
}

/// Worktree branch: `kas/<project-short-id>/<agent-name>`.
fn worktree_branch_name(project: ProjectId, agent: &AgentName) -> String {
    format!("kas/{}/{}", project_short_id(project), agent.as_str())
}

/// Path where `branch` is currently checked out, if any (from `git worktree list --porcelain`).
async fn branch_checkout_path(repo: &Path, branch: &str) -> Option<PathBuf> {
    let output = git(repo, &["worktree", "list", "--porcelain"]).await.ok()?;
    let expected = format!("branch refs/heads/{branch}");
    let mut current_path: Option<PathBuf> = None;
    for line in output.lines() {
        if let Some(path) = line.strip_prefix("worktree ") {
            current_path = Some(PathBuf::from(path));
        } else if line == expected {
            return current_path;
        } else if line.is_empty() {
            current_path = None;
        }
    }
    None
}

/// Plain user-facing copy when a branch is already checked out elsewhere.
const BRANCH_IN_USE_MESSAGE: &str =
    "Couldn't prepare the agent's working copy: the branch is in use by another worktree.";

fn is_branch_in_use_message(message: &str) -> bool {
    message.contains("already used by worktree") || message.contains("already checked out")
}

fn map_create_worktree_error(err: RuntimeError) -> AppError {
    let message = err.to_string();
    if is_branch_in_use_message(&message) {
        tracing::warn!(raw = %message, "worktree create failed: branch already in use");
        AppError::Validation(BRANCH_IN_USE_MESSAGE.into())
    } else {
        AppError::from(err)
    }
}

#[cfg(test)]
mod branch_name_tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::{
        BRANCH_IN_USE_MESSAGE, map_create_worktree_error, project_short_id, worktree_branch_name,
    };
    use crate::RuntimeError;
    use kas_app::AppError;
    use kas_domain::{AgentName, ProjectId};
    use uuid::Uuid;

    #[test]
    fn branch_in_use_maps_to_plain_validation_message() {
        let raw = RuntimeError::message(
            "git worktree add failed: fatal: 'kas/deadbeef/worker' is already used by worktree at /tmp/other",
        );
        let mapped = map_create_worktree_error(raw);
        match mapped {
            AppError::Validation(message) => {
                assert_eq!(message, BRANCH_IN_USE_MESSAGE);
                assert!(!message.contains("fatal:"));
                assert!(!message.contains("/tmp/"));
            }
            other => panic!("expected Validation, got {other:?}"),
        }
    }

    #[test]
    fn branch_uses_kas_prefix_and_short_project_id() {
        let project =
            ProjectId::from_uuid(Uuid::from_u128(0x0123_4567_89ab_cdef_0123_4567_89ab_cdef));
        let agent = AgentName::new("worker").expect("agent");
        let short = project_short_id(project);
        assert_eq!(short.len(), 8);
        assert_eq!(
            worktree_branch_name(project, &agent),
            format!("kas/{short}/worker")
        );
        assert!(short.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn different_projects_get_different_branches() {
        let a = ProjectId::from_uuid(Uuid::from_u128(0x1111_0000_0000_0000_0000_0000_0000_0001));
        let b = ProjectId::from_uuid(Uuid::from_u128(0x2222_0000_0000_0000_0000_0000_0000_0002));
        let agent = AgentName::new("worker").expect("agent");
        assert_ne!(
            worktree_branch_name(a, &agent),
            worktree_branch_name(b, &agent)
        );
    }
}

async fn ensure_under_base(base: &Path, worktree: &Path) -> AppResult<()> {
    let base = tokio::fs::canonicalize(base).await.map_err(|source| {
        AppError::from(RuntimeError::io(
            format!("canonicalize workspace base {}", base.display()),
            source,
        ))
    })?;
    let candidate = tokio::fs::canonicalize(worktree).await.map_err(|source| {
        AppError::from(RuntimeError::io(
            format!("canonicalize worktree {}", worktree.display()),
            source,
        ))
    })?;
    if !candidate.starts_with(&base) {
        return Err(AppError::Validation(format!(
            "refusing to remove worktree outside {}: {}",
            base.display(),
            worktree.display()
        )));
    }
    Ok(())
}

/// Safe worktree removal: porcelain status first (locale-independent), then `git worktree remove`
/// without `--force`.
async fn remove_worktree_inner(
    worktree: &Path,
    extra_env: &[(&str, &OsStr)],
) -> AppResult<WorktreeRemoval> {
    let status = git_with_env(
        worktree,
        &["status", "--porcelain", "--untracked-files=normal"],
        extra_env,
    )
    .await
    .map_err(AppError::from)?;
    if !status.trim().is_empty() {
        return Ok(WorktreeRemoval::KeptWithChanges);
    }
    let path_str = worktree.to_string_lossy();
    let common = git_with_env(worktree, &["rev-parse", "--git-common-dir"], extra_env)
        .await
        .map_err(AppError::from)?;
    let common = common.trim();
    let git_dir = if Path::new(common).is_absolute() {
        PathBuf::from(common)
    } else {
        worktree.join(common)
    };
    git_with_env(
        &git_dir,
        &["worktree", "remove", path_str.as_ref()],
        extra_env,
    )
    .await
    .map_err(AppError::from)?;
    Ok(WorktreeRemoval::Removed)
}

fn ensure_git_work_tree(repo: &Path) -> Result<(), RuntimeError> {
    if !repo.join(".git").exists() {
        return Err(RuntimeError::message(format!(
            "not a git work tree: {}",
            repo.display()
        )));
    }
    Ok(())
}

async fn branch_exists(repo: &Path, branch: &str) -> bool {
    git(
        repo,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
    )
    .await
    .is_ok()
}

#[cfg(test)]
mod first_commit_tests {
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
