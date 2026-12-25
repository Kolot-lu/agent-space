//! Filesystem [`EnvGuardFiles`]: Cursor CLI `.env*` deny rules in an agent worktree.
//!
//! Rules name the user's checkouts by absolute path, so the agent's own worktree (where it may
//! create a `.env` from `.env.example`) stays readable.

use crate::git::cmd::git_raw;
use crate::git::exclude::add_exclude;
use kas_app::ports::{EnvDenyStyle, EnvGuardFiles, EnvGuardOutcome};
use kas_app::{AppError, AppResult};
use kas_domain::slash_path;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

const CURSOR_REL: &str = ".cursor/cli.json";

/// Writes Cursor CLI deny rules into a worktree's `.cursor/cli.json`.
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
    async fn apply(
        &self,
        worktree: &Path,
        style: EnvDenyStyle,
        protected_roots: &[PathBuf],
    ) -> AppResult<EnvGuardOutcome> {
        let rules = cursor_rules(protected_roots);
        if !style.writes_worktree_file() || rules.is_empty() {
            return Ok(EnvGuardOutcome::AlreadyPresent);
        }
        if is_tracked(worktree, CURSOR_REL).await? {
            return Ok(EnvGuardOutcome::SkippedTracked {
                file: PathBuf::from(CURSOR_REL),
            });
        }
        let path = worktree.join(CURSOR_REL);
        let mut value = match read_optional(&path)? {
            None => json!({}),
            Some(text) => serde_json::from_str(&text)
                .map_err(|_| AppError::Validation(".cursor/cli.json is not valid JSON".into()))?,
        };
        let outcome = if add_missing_deny(&mut value, &rules)? {
            write_json(&path, &value)?;
            EnvGuardOutcome::Written
        } else {
            EnvGuardOutcome::AlreadyPresent
        };
        add_exclude(worktree, CURSOR_REL)?;
        Ok(outcome)
    }
}

/// `Read(<root>/**/.env)` and `Read(<root>/**/.env.*)` for each root and its canonical form.
fn cursor_rules(roots: &[PathBuf]) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    for root in roots.iter().filter(|root| root.is_absolute()) {
        let real = fs::canonicalize(root).unwrap_or_else(|_| root.clone());
        for text in [slash_path(root), slash_path(&real)] {
            if !paths.contains(&text) {
                paths.push(text);
            }
        }
    }
    paths
        .iter()
        .flat_map(|path| {
            [
                format!("Read({path}/**/.env)"),
                format!("Read({path}/**/.env.*)"),
            ]
        })
        .collect()
}

fn add_missing_deny(value: &mut Value, rules: &[String]) -> AppResult<bool> {
    let invalid = |what: &str| AppError::Validation(format!(".cursor/cli.json {what}"));
    let root = value
        .as_object_mut()
        .ok_or_else(|| invalid("must be a JSON object"))?;
    let permissions = root
        .entry("permissions")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(|| invalid("permissions must be an object"))?;
    permissions.entry("allow").or_insert_with(|| json!([]));
    let deny = permissions
        .entry("deny")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or_else(|| invalid("permissions.deny must be an array"))?;
    let mut changed = false;
    for rule in rules {
        if !deny.iter().any(|item| item.as_str() == Some(rule)) {
            deny.push(Value::String(rule.clone()));
            changed = true;
        }
    }
    Ok(changed)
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

fn write_json(path: &Path, value: &Value) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| runtime("create env deny dir", &err))?;
    }
    let text = serde_json::to_string_pretty(value)
        .map_err(|_| AppError::Runtime("serialize env deny file".into()))?;
    fs::write(path, format!("{text}\n")).map_err(|err| runtime("write env deny file", &err))
}

fn runtime(context: &str, err: &std::io::Error) -> AppError {
    AppError::Runtime(format!("{context}: {err}"))
}
