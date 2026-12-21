//! Filesystem [`EnvGuardFiles`]: provider `.env*` deny rules in a worktree.

use crate::git::cmd::git_raw;
use crate::git::exclude::add_exclude;
use kas_app::ports::{EnvDenyStyle, EnvGuardFiles, EnvGuardOutcome};
use kas_app::{AppError, AppResult};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

const CLAUDE_REL: &str = ".claude/settings.local.json";
const CURSOR_REL: &str = ".cursorignore";
const CLAUDE_DENY: &[&str] = &[
    "Read(./.env)",
    "Read(./.env.*)",
    "Read(**/.env)",
    "Read(**/.env.*)",
];
const CURSOR_LINES: &[&str] = &[".env", ".env.*"];

/// Writes Claude settings or `.cursorignore` deny rules into a worktree.
#[derive(Debug, Default, Clone, Copy)]
pub struct FsEnvGuardFiles;

impl FsEnvGuardFiles {
    /// Creates an env-guard adapter.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl EnvGuardFiles for FsEnvGuardFiles {
    async fn apply(&self, worktree: &Path, style: EnvDenyStyle) -> AppResult<EnvGuardOutcome> {
        match style {
            EnvDenyStyle::ClaudeSettings => apply_claude(worktree).await,
            EnvDenyStyle::CursorIgnore => apply_cursor(worktree).await,
        }
    }
}

async fn apply_claude(worktree: &Path) -> AppResult<EnvGuardOutcome> {
    if is_tracked(worktree, CLAUDE_REL).await? {
        return Ok(skipped(CLAUDE_REL));
    }
    let path = worktree.join(".claude").join("settings.local.json");
    let outcome = match read_optional(&path)? {
        None => {
            write_new_claude(&path)?;
            EnvGuardOutcome::Written
        }
        Some(text) => merge_claude(&path, &text)?,
    };
    add_exclude(worktree, CLAUDE_REL)?;
    Ok(outcome)
}

async fn apply_cursor(worktree: &Path) -> AppResult<EnvGuardOutcome> {
    if is_tracked(worktree, CURSOR_REL).await? {
        return Ok(skipped(CURSOR_REL));
    }
    let path = worktree.join(CURSOR_REL);
    let outcome = match read_optional(&path)? {
        None => {
            write_text(&path, ".env\n.env.*\n")?;
            EnvGuardOutcome::Written
        }
        Some(text) => merge_cursor(&path, &text)?,
    };
    add_exclude(worktree, CURSOR_REL)?;
    Ok(outcome)
}

fn write_new_claude(path: &Path) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| runtime("create claude settings dir", &err))?;
    }
    let body = json!({
        "permissions": { "deny": CLAUDE_DENY }
    });
    let text = serde_json::to_string_pretty(&body)
        .map_err(|_| AppError::Runtime("serialize claude settings".into()))?;
    write_text(path, &format!("{text}\n"))
}

fn merge_claude(path: &Path, text: &str) -> AppResult<EnvGuardOutcome> {
    let mut value: Value = serde_json::from_str(text)
        .map_err(|_| AppError::Validation("claude settings.local.json is not valid JSON".into()))?;
    if !add_missing_deny(&mut value)? {
        return Ok(EnvGuardOutcome::AlreadyPresent);
    }
    let next = serde_json::to_string_pretty(&value)
        .map_err(|_| AppError::Runtime("serialize claude settings".into()))?;
    write_text(path, &format!("{next}\n"))?;
    Ok(EnvGuardOutcome::Written)
}

fn add_missing_deny(value: &mut Value) -> AppResult<bool> {
    let root = value.as_object_mut().ok_or_else(|| {
        AppError::Validation("claude settings.local.json must be a JSON object".into())
    })?;
    let permissions = root.entry("permissions").or_insert_with(|| json!({}));
    let permissions = permissions.as_object_mut().ok_or_else(|| {
        AppError::Validation("claude settings.local.json permissions must be an object".into())
    })?;
    let deny = permissions.entry("deny").or_insert_with(|| json!([]));
    let deny = deny.as_array_mut().ok_or_else(|| {
        AppError::Validation("claude settings.local.json permissions.deny must be an array".into())
    })?;
    let mut changed = false;
    for rule in CLAUDE_DENY {
        if deny.iter().any(|item| item.as_str() == Some(*rule)) {
            continue;
        }
        deny.push(Value::String((*rule).to_owned()));
        changed = true;
    }
    Ok(changed)
}

fn merge_cursor(path: &Path, text: &str) -> AppResult<EnvGuardOutcome> {
    let missing: Vec<&str> = CURSOR_LINES
        .iter()
        .copied()
        .filter(|line| !text.lines().any(|item| item.trim() == *line))
        .collect();
    if missing.is_empty() {
        return Ok(EnvGuardOutcome::AlreadyPresent);
    }
    let mut next = text.to_owned();
    if !next.is_empty() && !next.ends_with('\n') {
        next.push('\n');
    }
    for line in missing {
        next.push_str(line);
        next.push('\n');
    }
    write_text(path, &next)?;
    Ok(EnvGuardOutcome::Written)
}

async fn is_tracked(worktree: &Path, rel: &str) -> AppResult<bool> {
    let result = git_raw(worktree, &["ls-files", "--error-unmatch", "--", rel], &[])
        .await
        .map_err(AppError::from)?;
    Ok(result.status_success)
}

fn read_optional(path: &Path) -> AppResult<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(runtime("read env deny file", &err)),
    }
}

fn write_text(path: &Path, text: &str) -> AppResult<()> {
    fs::write(path, text).map_err(|err| runtime("write env deny file", &err))
}

fn skipped(rel: &str) -> EnvGuardOutcome {
    EnvGuardOutcome::SkippedTracked {
        file: PathBuf::from(rel),
    }
}

fn runtime(context: &str, err: &std::io::Error) -> AppError {
    AppError::Runtime(format!("{context}: {err}"))
}
