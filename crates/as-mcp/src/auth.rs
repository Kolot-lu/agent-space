//! Bearer-token registry and axum auth middleware.

use as_domain::{AgentId, ProjectId};
use axum::{
    body::Body,
    extract::State,
    http::{HeaderMap, Request, StatusCode, header},
    middleware::Next,
    response::Response,
};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// Which MCP toolset a token unlocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToolsetKind {
    /// Coordinator tools (§8).
    Coordinator,
    /// Worker tools (§8).
    Worker,
}

impl ToolsetKind {
    /// Stable lowercase label for tool results.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Coordinator => "coordinator",
            Self::Worker => "worker",
        }
    }
}

/// Identity bound to a registered bearer token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpCaller {
    /// Calling agent.
    pub agent_id: AgentId,
    /// Project scope for the token.
    pub project_id: ProjectId,
    /// Toolset the token may use.
    pub toolset: ToolsetKind,
}

/// Maps bearer strings to [`McpCaller`]. Unknown tokens are rejected with HTTP 401.
#[derive(Debug, Default)]
pub struct TokenRegistry {
    tokens: RwLock<HashMap<String, McpCaller>>,
}

impl TokenRegistry {
    /// Empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers or replaces a bearer token binding.
    ///
    /// # Errors
    /// Returns [`TokenRegistryError::Poisoned`] if the lock is poisoned.
    pub fn insert(
        &self,
        token: impl Into<String>,
        caller: McpCaller,
    ) -> Result<(), TokenRegistryError> {
        let mut map = self
            .tokens
            .write()
            .map_err(|_| TokenRegistryError::Poisoned)?;
        map.insert(token.into(), caller);
        Ok(())
    }

    /// Looks up a bearer token.
    #[must_use]
    pub fn resolve(&self, token: &str) -> Option<McpCaller> {
        self.tokens
            .read()
            .ok()
            .and_then(|map| map.get(token).cloned())
    }

    /// Removes every token bound to `agent` (stop / delete). No-op if none match.
    ///
    /// # Errors
    /// Returns [`TokenRegistryError::Poisoned`] if the lock is poisoned.
    pub fn remove_agent(&self, agent: AgentId) -> Result<(), TokenRegistryError> {
        let mut map = self
            .tokens
            .write()
            .map_err(|_| TokenRegistryError::Poisoned)?;
        map.retain(|_, caller| caller.agent_id != agent);
        Ok(())
    }
}

/// Errors from mutating the token registry.
#[derive(Debug, thiserror::Error)]
pub enum TokenRegistryError {
    /// Internal lock poisoned.
    #[error("token registry lock poisoned")]
    Poisoned,
    /// The OS RNG failed while generating a bearer token.
    #[error("failed to generate a bearer token: {0}")]
    Rng(String),
}

/// A fresh, unguessable bearer token: 32 bytes from the OS RNG, hex-encoded (64 chars). Not
/// derived from any id or timestamp, unlike a UUID, since this value is a secret.
///
/// # Errors
/// Returns [`TokenRegistryError::Rng`] if the OS RNG is unavailable.
pub(crate) fn new_token() -> Result<String, TokenRegistryError> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|err| TokenRegistryError::Rng(err.to_string()))?;
    Ok(bytes
        .iter()
        .fold(String::with_capacity(64), |mut out, byte| {
            use std::fmt::Write;
            let _ = write!(out, "{byte:02x}");
            out
        }))
}

/// Extracts `Bearer <token>` from an Authorization header map.
#[must_use]
pub(crate) fn extract_bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|auth| auth.strip_prefix("Bearer "))
}

/// Axum middleware: missing/unknown bearer → HTTP 401.
pub(crate) async fn auth_middleware(
    State(tokens): State<Arc<TokenRegistry>>,
    request: Request<Body>,
    next: Next,
) -> Result<Response, StatusCode> {
    match extract_bearer(request.headers()).and_then(|tok| tokens.resolve(tok)) {
        Some(_) => Ok(next.run(request).await),
        None => Err(StatusCode::UNAUTHORIZED),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use as_domain::{AgentId, ProjectId};
    use std::str::FromStr;

    #[test]
    fn resolve_unknown_is_none() {
        let registry = TokenRegistry::new();
        assert!(registry.resolve("nope").is_none());
    }

    #[test]
    fn insert_and_resolve() {
        let registry = TokenRegistry::new();
        let caller = McpCaller {
            agent_id: AgentId::from_str("00000000-0000-0000-0000-000000000000").unwrap(),
            project_id: ProjectId::from_str("00000000-0000-0000-0000-000000000001").unwrap(),
            toolset: ToolsetKind::Coordinator,
        };
        registry.insert("tok-c", caller.clone()).unwrap();
        assert_eq!(registry.resolve("tok-c"), Some(caller));
    }

    #[test]
    fn new_token_is_64_hex_chars_and_differs_between_calls() {
        let a = new_token().unwrap();
        let b = new_token().unwrap();
        assert_eq!(a.len(), 64, "token: {a}");
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()), "token: {a}");
        assert_ne!(a, b, "two generated tokens must not collide");
    }
}
