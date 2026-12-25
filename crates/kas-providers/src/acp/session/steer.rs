//! Live steering of the running ACP turn (`_session/steering`).

use super::acp_error_message;
use crate::acp::steering::{
    STEERING_INJECTED, STEERING_PROMPT_REQUIRED, SteeringRequest, steering_advertised,
};
use agent_client_protocol::v1::schema::{ContentBlock, Meta};
use agent_client_protocol::{Agent, ErrorCode};
use kas_app::{AppError, AppResult, SteerOutcome};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::sync::oneshot;

/// Bound for one steering round-trip; the agent answers as soon as the input is queued.
const STEER_TIMEOUT: Duration = Duration::from_secs(5);

/// Whether a session steers: the profile allows it and the agent advertised it at `initialize`.
#[derive(Debug, Clone, Default)]
pub(in crate::acp) struct SteeringFlag {
    allowed: bool,
    on: Arc<AtomicBool>,
}

impl SteeringFlag {
    /// Off until [`Self::record`] sees the agent's advertisement.
    pub(in crate::acp) fn new(allowed: bool) -> Self {
        Self {
            allowed,
            on: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Reads `InitializeResponse._meta`.
    pub(in crate::acp) fn record(&self, meta: Option<&Meta>) {
        let on = self.allowed && steering_advertised(meta);
        self.on.store(on, Ordering::Release);
    }

    pub(in crate::acp) fn is_on(&self) -> bool {
        self.on.load(Ordering::Acquire)
    }

    /// The agent refused the method after all; later input queues.
    pub(in crate::acp) fn turn_off(&self) {
        self.on.store(false, Ordering::Release);
    }
}

/// Sends one steering request without blocking the session loop. With no turn open it answers
/// [`SteerOutcome::NotRunning`] without asking the agent.
pub(in crate::acp) fn spawn_steer(
    cx: agent_client_protocol::v1::ConnectionTo<Agent>,
    session_id: agent_client_protocol::v1::schema::SessionId,
    turn_open: bool,
    blocks: Vec<ContentBlock>,
    reply: oneshot::Sender<AppResult<SteerOutcome>>,
) {
    if !turn_open {
        let _ = reply.send(Ok(SteerOutcome::NotRunning));
        return;
    }
    tokio::spawn(async move {
        let request = SteeringRequest::prompt_required(session_id, blocks);
        let sent = tokio::time::timeout(STEER_TIMEOUT, cx.send_request(request).block_task());
        let result = match sent.await {
            Ok(Ok(response)) => Ok(outcome(&response.outcome)),
            Ok(Err(err)) if err.code == ErrorCode::METHOD_NOT_FOUND => {
                Ok(SteerOutcome::Unsupported)
            }
            Ok(Err(err)) => Err(AppError::Provider(acp_error_message(&err))),
            Err(_) => Err(AppError::Provider(
                "ACP steering request timed out".to_owned(),
            )),
        };
        let _ = reply.send(result);
    });
}

fn outcome(raw: &str) -> SteerOutcome {
    match raw {
        // `startedNewTurn` only happens without `promptRequired`; the input was still delivered.
        STEERING_INJECTED | "startedNewTurn" => SteerOutcome::Injected,
        STEERING_PROMPT_REQUIRED => SteerOutcome::NotRunning,
        _ => SteerOutcome::Unsupported,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steering_meta() -> Meta {
        let mut meta = Meta::new();
        meta.insert(
            "steering".to_owned(),
            serde_json::json!({ "supported": true }),
        );
        meta
    }

    #[test]
    fn flag_needs_both_profile_and_agent() {
        let allowed = SteeringFlag::new(true);
        assert!(!allowed.is_on());
        allowed.record(Some(&steering_meta()));
        assert!(allowed.is_on());
        allowed.turn_off();
        assert!(!allowed.is_on());
        let denied = SteeringFlag::new(false);
        denied.record(Some(&steering_meta()));
        assert!(!denied.is_on());
    }

    #[test]
    fn outcomes_map_to_delivery() {
        assert_eq!(outcome("injected"), SteerOutcome::Injected);
        assert_eq!(outcome("promptRequired"), SteerOutcome::NotRunning);
        assert_eq!(outcome("somethingElse"), SteerOutcome::Unsupported);
    }
}
