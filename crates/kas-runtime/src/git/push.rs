//! `git push` of one branch over https with token auth that never touches argv, URL or logs.

use super::cmd::git_raw;
use kas_app::{AppError, AppResult, PushAuth, PushOutcome};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

const REDACTED: &str = "[redacted]";
const REASON_MAX: usize = 400;

/// Pushes `branch` from `worktree` to `remote` without forcing.
pub(super) async fn push_branch_inner(
    worktree: &Path,
    branch: &str,
    remote: &str,
    auth: Option<&PushAuth>,
) -> AppResult<PushOutcome> {
    check_branch(worktree, branch).await?;
    let sha = head_sha(worktree, branch).await?;
    push_ref(worktree, sha, push_args(remote, branch), remote, auth).await
}

/// Pushes `commit` to `refs/heads/<branch>` on `remote` without forcing.
pub(super) async fn push_commit_inner(
    repo: &Path,
    commit: &str,
    branch: &str,
    remote: &str,
    auth: Option<&PushAuth>,
) -> AppResult<PushOutcome> {
    check_branch(repo, branch).await?;
    let refspec = format!("{commit}:refs/heads/{branch}");
    push_ref(
        repo,
        commit.to_owned(),
        refspec_args(remote, &refspec),
        remote,
        auth,
    )
    .await
}

async fn push_ref(
    cwd: &Path,
    sha: String,
    args: Vec<String>,
    remote: &str,
    auth: Option<&PushAuth>,
) -> AppResult<PushOutcome> {
    check_remote(remote)?;
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let helper = match auth {
        Some(_) => Some(AskpassDir::create().await?),
        None => None,
    };
    let env = push_env(helper.as_ref(), auth);
    let env_refs: Vec<(&str, &OsStr)> = env.iter().map(|(k, v)| (*k, v.as_os_str())).collect();
    let output = git_raw(cwd, &arg_refs, &env_refs).await;
    drop(helper);
    let output = output.map_err(AppError::from)?;
    if output.status_success {
        return Ok(PushOutcome::Pushed { sha });
    }
    // `--porcelain` reports the per-ref verdict on stdout, the explanation on stderr.
    let stderr = redact(&format!("{}\n{}", output.stdout, output.stderr), auth);
    if is_refusal(&stderr) {
        return Ok(PushOutcome::Rejected {
            reason: refusal_reason(&stderr),
        });
    }
    Err(AppError::Runtime(format!(
        "git push failed: {}",
        refusal_reason(&stderr)
    )))
}

/// Argv of the push child. Holds no credential; tests assert that.
pub(super) fn push_args(remote: &str, branch: &str) -> Vec<String> {
    refspec_args(remote, &format!("refs/heads/{branch}:refs/heads/{branch}"))
}

fn refspec_args(remote: &str, refspec: &str) -> Vec<String> {
    [
        "-c",
        "credential.helper=",
        "push",
        "--no-verify",
        "--porcelain",
        "--",
        remote,
        refspec,
    ]
    .iter()
    .map(|item| (*item).to_owned())
    .collect()
}

/// Environment of the push child only. The token lives here and nowhere else.
pub(super) fn push_env(
    helper: Option<&AskpassDir>,
    auth: Option<&PushAuth>,
) -> Vec<(&'static str, std::ffi::OsString)> {
    let mut env = vec![("GIT_TERMINAL_PROMPT", "0".into())];
    if let (Some(dir), Some(auth)) = (helper, auth) {
        env.push(("GIT_ASKPASS", dir.script().into()));
        env.push(("KAS_PUSH_USER", auth.username.clone().into()));
        env.push(("KAS_PUSH_TOKEN", auth.token.expose().into()));
    }
    env
}

async fn check_branch(worktree: &Path, branch: &str) -> AppResult<()> {
    let name = format!("refs/heads/{branch}");
    let valid = !branch.is_empty()
        && !branch.starts_with(['-', '+'])
        && git_raw(worktree, &["check-ref-format", &name], &[])
            .await
            .map_err(AppError::from)?
            .status_success;
    if valid {
        Ok(())
    } else {
        Err(AppError::Validation(format!(
            "`{branch}` is not a valid branch name"
        )))
    }
}

fn check_remote(remote: &str) -> AppResult<()> {
    let authority = remote
        .split_once("://")
        .map(|(_, rest)| rest.split('/').next().unwrap_or_default());
    if remote.is_empty()
        || remote.starts_with('-')
        || authority.is_some_and(|text| text.contains('@') && !text.starts_with("git@"))
    {
        return Err(AppError::Validation(
            "remote must be a plain url without credentials".into(),
        ));
    }
    Ok(())
}

async fn head_sha(worktree: &Path, branch: &str) -> AppResult<String> {
    let name = format!("refs/heads/{branch}");
    let output = git_raw(worktree, &["rev-parse", "--verify", &name], &[])
        .await
        .map_err(AppError::from)?;
    if !output.status_success {
        return Err(AppError::Validation(format!("branch `{branch}` not found")));
    }
    Ok(output.stdout.trim().to_owned())
}

fn redact(text: &str, auth: Option<&PushAuth>) -> String {
    match auth {
        Some(item) if !item.token.expose().is_empty() => {
            text.replace(item.token.expose(), REDACTED)
        }
        _ => text.to_owned(),
    }
}

fn is_refusal(stderr: &str) -> bool {
    [
        "[rejected]",
        "[remote rejected]",
        "non-fast-forward",
        "Updates were rejected",
        "protected branch",
        "pre-receive hook declined",
    ]
    .iter()
    .any(|marker| stderr.contains(marker))
}

fn refusal_reason(stderr: &str) -> String {
    let lines: Vec<&str> = stderr
        .lines()
        .map(str::trim)
        .filter(|line| {
            line.contains("rejected")
                || line.starts_with("remote:")
                || line.starts_with("fatal:")
                || line.starts_with("hint:")
        })
        .collect();
    let text = if lines.is_empty() {
        stderr.trim().to_owned()
    } else {
        lines.join("; ")
    };
    kas_domain::truncate_bytes(&text, REASON_MAX)
}

/// Private temp directory (0700 on unix) holding the askpass script. Removed on drop.
pub(super) struct AskpassDir {
    dir: PathBuf,
}

impl AskpassDir {
    async fn create() -> AppResult<Self> {
        let mut bytes = [0_u8; 12];
        getrandom::fill(&mut bytes)
            .map_err(|err| AppError::Runtime(format!("askpass random name: {err}")))?;
        let dir = std::env::temp_dir().join(format!("kas-askpass-{}", hex::encode(bytes)));
        let created = Self { dir };
        created.write().await?;
        Ok(created)
    }

    async fn write(&self) -> AppResult<()> {
        make_private_dir(&self.dir)?;
        let script = self.script();
        tokio::fs::write(&script, SCRIPT_BODY)
            .await
            .map_err(|err| AppError::Runtime(format!("write askpass helper: {err}")))?;
        // Other systems have no executable bit to set.
        #[cfg(unix)]
        make_executable(&script)?;
        Ok(())
    }

    pub(super) fn script(&self) -> PathBuf {
        self.dir.join(SCRIPT_NAME)
    }
}

impl Drop for AskpassDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[cfg(unix)]
const SCRIPT_NAME: &str = "askpass.sh";
#[cfg(unix)]
const SCRIPT_BODY: &str = "#!/bin/sh\ncase \"$1\" in\n  Username*) printf '%s\\n' \"$KAS_PUSH_USER\" ;;\n  *) printf '%s\\n' \"$KAS_PUSH_TOKEN\" ;;\nesac\n";
#[cfg(windows)]
const SCRIPT_NAME: &str = "askpass.cmd";
#[cfg(windows)]
const SCRIPT_BODY: &str = "@echo off\r\necho %1 | findstr /B /C:\"Username\" >nul && (echo %KAS_PUSH_USER%) || (echo %KAS_PUSH_TOKEN%)\r\n";

#[cfg(unix)]
fn make_private_dir(dir: &Path) -> AppResult<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(dir)
        .map_err(|err| AppError::Runtime(format!("create askpass dir: {err}")))
}

#[cfg(not(unix))]
fn make_private_dir(dir: &Path) -> AppResult<()> {
    std::fs::create_dir(dir).map_err(|err| AppError::Runtime(format!("create askpass dir: {err}")))
}

#[cfg(unix)]
fn make_executable(script: &Path) -> AppResult<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(script, std::fs::Permissions::from_mode(0o700))
        .map_err(|err| AppError::Runtime(format!("chmod askpass helper: {err}")))
}

#[cfg(test)]
#[path = "push_tests.rs"]
mod tests;
