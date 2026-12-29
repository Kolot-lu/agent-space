//! Resume a provider session with ACP `session/load`.

use crate::error::ProviderError;
use agent_client_protocol::Agent;
use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::v1::schema::{
    LoadSessionRequest, McpServer, Meta, NewSessionRequest, SessionId as AcpSessionId,
};
use kas_domain::SessionId;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// How long the agent may take to reload a session before the app falls back to a fresh one.
const LOAD_TIMEOUT: Duration = Duration::from_secs(30);

const FAILED_PREFIX: &str = "session/load failed: ";

/// Switch shared with the notification handler: while set, `session/update` notifications are
/// the agent replaying history and must not reach the event sink.
#[derive(Clone, Default)]
pub(super) struct ReplayGate(Arc<AtomicBool>);

impl ReplayGate {
    pub(super) fn is_replaying(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    fn set(&self, replaying: bool) {
        self.0.store(replaying, Ordering::SeqCst);
    }
}

/// Session parameters shared by `session/new` and `session/load`.
pub(super) struct OpenTarget {
    pub(super) cwd: PathBuf,
    pub(super) mcp_servers: Vec<McpServer>,
    pub(super) additional_directories: Vec<PathBuf>,
    /// Provider settings sent as `_meta` (Claude `.env*` deny rules), when any.
    pub(super) meta: Option<Meta>,
}

/// Wraps `detail` as the error the app treats as "fall back to a fresh session".
pub(super) fn failed(detail: impl std::fmt::Display) -> ProviderError {
    ProviderError::provider(format!("{FAILED_PREFIX}{detail}"))
}

/// Gives any start error the `session/load failed:` prefix (once).
pub(super) fn into_failed(err: ProviderError) -> ProviderError {
    match err {
        ProviderError::Provider(message) if message.starts_with(FAILED_PREFIX) => {
            ProviderError::Provider(message)
        }
        other => failed(other),
    }
}

/// Opens the session: reloads `resume` when given, otherwise creates a new one.
///
/// # Errors
/// A resume failure carries the `session/load failed:` prefix (see [`load_session`]).
pub(super) async fn open_session(
    cx: &ConnectionTo<Agent>,
    resume: Option<SessionId>,
    target: OpenTarget,
    agent_supports_load: bool,
    gate: &ReplayGate,
) -> Result<(SessionId, AcpSessionId), ProviderError> {
    if let Some(id) = resume {
        let acp_id = load_session(cx, &id, target, agent_supports_load, gate).await?;
        return Ok((id, acp_id));
    }
    let mut request = NewSessionRequest::new(target.cwd);
    if !target.mcp_servers.is_empty() {
        request = request.mcp_servers(target.mcp_servers);
    }
    if !target.additional_directories.is_empty() {
        request = request.additional_directories(target.additional_directories);
    }
    if let Some(meta) = target.meta {
        request = request.meta(meta);
    }
    let created = cx
        .send_request(request)
        .block_task()
        .await
        .map_err(|err| ProviderError::provider(format!("session/new failed: {err}")))?;
    let id = SessionId::new(created.session_id.0.to_string())
        .map_err(|err| ProviderError::provider(format!("invalid ACP session id: {err}")))?;
    Ok((id, created.session_id))
}

/// Reloads `id` on the agent. History the agent replays before the response is dropped.
async fn load_session(
    cx: &ConnectionTo<Agent>,
    id: &SessionId,
    target: OpenTarget,
    agent_supports_load: bool,
    gate: &ReplayGate,
) -> Result<AcpSessionId, ProviderError> {
    if !agent_supports_load {
        return Err(failed("agent does not advertise loadSession"));
    }
    let acp_id = AcpSessionId::new(id.as_str());
    let mut request = LoadSessionRequest::new(acp_id.clone(), target.cwd);
    if !target.mcp_servers.is_empty() {
        request = request.mcp_servers(target.mcp_servers);
    }
    if !target.additional_directories.is_empty() {
        request = request.additional_directories(target.additional_directories);
    }
    if let Some(meta) = target.meta {
        request = request.meta(meta);
    }
    gate.set(true);
    let outcome = tokio::time::timeout(LOAD_TIMEOUT, cx.send_request(request).block_task()).await;
    gate.set(false);
    match outcome {
        Ok(Ok(_)) => Ok(acp_id),
        Ok(Err(err)) => Err(failed(err)),
        Err(_) => Err(failed(format!(
            "timed out after {}s",
            LOAD_TIMEOUT.as_secs()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn into_failed_prefixes_once() {
        let plain = into_failed(ProviderError::provider("boom"));
        assert_eq!(plain.to_string(), "session/load failed: boom");
        assert_eq!(into_failed(plain).to_string(), "session/load failed: boom");
    }

    #[test]
    fn replay_gate_toggles() {
        let gate = ReplayGate::default();
        assert!(!gate.is_replaying());
        gate.set(true);
        assert!(gate.clone().is_replaying());
    }
}
