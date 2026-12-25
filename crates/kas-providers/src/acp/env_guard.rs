//! Keeps agents away from `.env*` files in the user's own checkouts.
//!
//! Three wire-level pieces, all built from [`LaunchSpec::protected_env_roots`]:
//! Claude `permissions.deny` rules sent as session settings, a refusal of permission requests
//! that touch a protected file, and a refusal of ACP `fs/read_text_file` for one.

use agent_client_protocol::v1::schema::{
    Meta, PermissionOptionKind, ReadTextFileRequest, ReadTextFileResponse, RequestPermissionRequest,
};
use agent_client_protocol::{Error, ErrorCode};
use kas_app::{EnvDenyStyle, LaunchSpec};
use kas_domain::{EnvReadPolicy, slash_path};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Message an agent gets when it tries to read a protected file.
pub(super) const BLOCKED: &str = "reading .env files of the user's repositories is blocked; use run_command(secrets=[…]) or create a .env in your own worktree from .env.example";

/// Raw-input keys that name the file a tool call reads.
const PATH_KEYS: &[&str] = &["file_path", "filePath", "path", "notebook_path"];

/// Per-session guard: the settings `_meta` for the session request and the read policy.
pub(super) struct SessionEnvGuard {
    pub(super) meta: Option<Meta>,
    pub(super) policy: Arc<EnvReadPolicy>,
}

impl SessionEnvGuard {
    pub(super) fn new(style: Option<EnvDenyStyle>, spec: &LaunchSpec) -> Self {
        Self {
            meta: session_meta(style, spec),
            policy: Arc::new(read_policy(spec)),
        }
    }
}

/// Each root as given plus its canonical form when that differs (macOS `/var` → `/private/var`).
pub(super) fn expand_roots(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for root in roots {
        let canonical = std::fs::canonicalize(root).ok();
        for path in std::iter::once(root.clone()).chain(canonical) {
            if !out.contains(&path) {
                out.push(path);
            }
        }
    }
    out
}

/// Read policy for one session: the user's checkouts against the agent's own directories.
pub(super) fn read_policy(spec: &LaunchSpec) -> EnvReadPolicy {
    let agent_roots: Vec<PathBuf> = std::iter::once(&spec.cwd)
        .chain(&spec.extra_dirs)
        .chain(&spec.read_dirs)
        .cloned()
        .collect();
    EnvReadPolicy::new(
        &expand_roots(&spec.protected_env_roots),
        &expand_roots(&agent_roots),
    )
}

/// Claude settings with the `.env*` deny rules, for providers that take them as settings.
/// Sent as `session/new` / `session/load` `_meta` over ACP and as `--settings` headless.
pub(crate) fn claude_settings(style: Option<EnvDenyStyle>, spec: &LaunchSpec) -> Option<Value> {
    if style != Some(EnvDenyStyle::ClaudeSessionSettings) {
        return None;
    }
    let rules = claude_rules(&expand_roots(&spec.protected_env_roots));
    (!rules.is_empty()).then(|| json!({ "permissions": { "deny": rules } }))
}

fn session_meta(style: Option<EnvDenyStyle>, spec: &LaunchSpec) -> Option<Meta> {
    let settings = claude_settings(style, spec)?;
    match json!({ "claudeCode": { "options": { "settings": settings } } }) {
        Value::Object(map) => Some(map),
        _ => None,
    }
}

/// Claude Code `Read(...)` deny rules for `.env*` under each root. Claude matches absolute
/// paths written as `//path`; on Windows `C:\dir` is matched as `/c/dir`.
pub(super) fn claude_rules(roots: &[PathBuf]) -> Vec<String> {
    roots
        .iter()
        .filter_map(|root| claude_path(root))
        .flat_map(|path| {
            [
                format!("Read(/{path}/**/.env)"),
                format!("Read(/{path}/**/.env.*)"),
            ]
        })
        .collect()
}

fn claude_path(root: &Path) -> Option<String> {
    let text = slash_path(root);
    let bytes = text.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        let drive = char::from(bytes[0].to_ascii_lowercase());
        return Some(format!("/{drive}{}", &text[2..]));
    }
    text.starts_with('/')
        .then(|| text.trim_end_matches('/').to_owned())
}

/// Whether a permission request reads or edits a protected file.
pub(super) fn touches_protected(
    request: &RequestPermissionRequest,
    policy: &EnvReadPolicy,
) -> bool {
    if policy.is_empty() {
        return false;
    }
    let fields = &request.tool_call.fields;
    let located = fields
        .locations
        .iter()
        .flatten()
        .any(|location| policy.is_protected(&location.path));
    located
        || fields.raw_input.as_ref().is_some_and(|input| {
            PATH_KEYS
                .iter()
                .filter_map(|key| input.get(*key).and_then(Value::as_str))
                .any(|path| policy.is_protected(Path::new(path)))
        })
}

/// The first reject option of a request, used to refuse it at the wire.
pub(super) fn reject_option(request: &RequestPermissionRequest) -> Option<String> {
    request.options.iter().find_map(|option| {
        matches!(
            option.kind,
            PermissionOptionKind::RejectOnce | PermissionOptionKind::RejectAlways
        )
        .then(|| option.option_id.0.to_string())
    })
}

/// Answer to ACP `fs/read_text_file`. The client advertises no file-system capability, so every
/// read is refused; a protected path says why.
pub(super) fn refuse_read(
    request: &ReadTextFileRequest,
    policy: &EnvReadPolicy,
) -> Result<ReadTextFileResponse, Error> {
    if policy.is_protected(&request.path) {
        return Err(Error::new(ErrorCode::INVALID_PARAMS, BLOCKED));
    }
    Err(Error::method_not_found())
}

#[cfg(test)]
#[path = "env_guard_tests.rs"]
mod tests;
