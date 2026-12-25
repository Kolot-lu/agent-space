//! Which `.env*` paths an agent must never read, on every OS.
//!
//! Matching is string based, so Windows paths are handled the same on every host: both
//! separators are accepted, the `\\?\` verbatim prefix is dropped and comparison is always
//! case-insensitive (over-blocking `.ENV` on a case-sensitive file system is the safe side).
//! Callers canonicalize roots when they can; this module never touches the file system.

use super::dotenv::is_example_env_file;
use std::path::{Path, PathBuf};

/// True for `.env` and `.env.*` names in any letter case (templates included).
#[must_use]
pub fn is_env_file_name_any_case(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower == ".env" || lower.starts_with(".env.")
}

/// True for a `.env*` name that is not a template (`.example`, `.sample`, `.template`, `.dist`).
#[must_use]
pub fn is_protected_env_name(name: &str) -> bool {
    is_env_file_name_any_case(name) && !is_example_env_file(name)
}

/// `path` with forward slashes, without the Windows verbatim prefix or a trailing slash.
///
/// Keeps the letter case, for provider deny globs.
#[must_use]
pub fn slash_path(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let raw = if let Some(rest) = raw.strip_prefix("//?/UNC/") {
        format!("//{rest}")
    } else if let Some(rest) = raw.strip_prefix("//?/") {
        rest.to_owned()
    } else {
        raw
    };
    let trimmed = raw.trim_end_matches('/');
    if trimmed.is_empty() {
        raw
    } else {
        trimmed.to_owned()
    }
}

/// Normalized absolute path: lowercase components after the root marker.
#[derive(Debug, Clone, PartialEq, Eq)]
struct NormPath(Vec<String>);

impl NormPath {
    /// `None` for a relative path.
    fn parse(path: &Path) -> Option<Self> {
        let text = slash_path(path).to_lowercase();
        let (root, rest) = split_root(&text)?;
        let mut parts = vec![root];
        for part in rest.split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    if parts.len() > 1 {
                        parts.pop();
                    }
                }
                other => parts.push(other.to_owned()),
            }
        }
        Some(Self(parts))
    }

    fn starts_with(&self, root: &Self) -> bool {
        self.0.len() >= root.0.len() && self.0[..root.0.len()] == root.0[..]
    }

    fn file_name(&self) -> Option<&str> {
        (self.0.len() > 1).then(|| self.0[self.0.len() - 1].as_str())
    }
}

/// Root marker and the rest: `/` (Unix), `c:` (drive) or `//server` (UNC).
fn split_root(text: &str) -> Option<(String, &str)> {
    if let Some(rest) = text.strip_prefix("//") {
        let (server, tail) = rest.split_once('/').unwrap_or((rest, ""));
        return (!server.is_empty()).then(|| (format!("//{server}"), tail));
    }
    if let Some(rest) = text.strip_prefix('/') {
        return Some(("/".to_owned(), rest));
    }
    let bytes = text.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let rest = text[2..].trim_start_matches('/');
        return Some((text[..2].to_owned(), rest));
    }
    None
}

/// Decides whether a path is a user `.env*` file an agent must not read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EnvReadPolicy {
    user_roots: Vec<NormPath>,
    agent_roots: Vec<NormPath>,
    cwd: Option<PathBuf>,
}

impl EnvReadPolicy {
    /// `user_roots`: the user's own checkouts. `agent_roots`: the agent's checkouts, cwd first.
    ///
    /// An agent root equal to or inside a user root (an in-place agent) grants nothing.
    #[must_use]
    pub fn new(user_roots: &[PathBuf], agent_roots: &[PathBuf]) -> Self {
        let user: Vec<NormPath> = user_roots
            .iter()
            .filter_map(|root| NormPath::parse(root))
            .collect();
        let agent = agent_roots
            .iter()
            .filter_map(|root| NormPath::parse(root))
            .filter(|root| !user.iter().any(|user_root| root.starts_with(user_root)))
            .collect();
        Self {
            user_roots: user,
            agent_roots: agent,
            cwd: agent_roots.first().cloned(),
        }
    }

    /// True when no user root is known (nothing to protect).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.user_roots.is_empty()
    }

    /// True for a non-template `.env*` file under a user root and outside the agent's own
    /// checkouts. A relative path is resolved against the agent's cwd.
    #[must_use]
    pub fn is_protected(&self, path: &Path) -> bool {
        let parsed = NormPath::parse(path).or_else(|| {
            let cwd = self.cwd.as_ref()?;
            NormPath::parse(&cwd.join(path))
        });
        let Some(path) = parsed else {
            return false;
        };
        if !path.file_name().is_some_and(is_protected_env_name) {
            return false;
        }
        self.user_roots.iter().any(|root| path.starts_with(root))
            && !self.agent_roots.iter().any(|root| path.starts_with(root))
    }
}

#[cfg(test)]
#[path = "env_path_tests.rs"]
mod tests;
