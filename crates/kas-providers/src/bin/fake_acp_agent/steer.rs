//! `_session/steering` for the scripted agent.
//!
//! While a prompt turn runs, a steering request is logged to `FAKE_ACP_STEER_LOG` (one line of
//! prompt text), echoed as an assistant chunk `steered: <text>` and answered `injected`. With no
//! turn running it answers `promptRequired` and starts nothing.

use crate::script::Script;
use crate::turn::{notify_text_chunk, prompt_blocks_text};
use agent_client_protocol::v1::schema::Meta;
use agent_client_protocol::{Client, Result};
use kas_providers::steering::{
    STEERING_INJECTED, STEERING_PROMPT_REQUIRED, SteeringRequest, SteeringResponse,
};
use std::sync::atomic::{AtomicUsize, Ordering};

static OPEN_TURNS: AtomicUsize = AtomicUsize::new(0);

/// Marks a prompt turn as running until dropped.
pub(crate) struct TurnOpen;

impl TurnOpen {
    pub(crate) fn enter() -> Self {
        OPEN_TURNS.fetch_add(1, Ordering::SeqCst);
        Self
    }
}

impl Drop for TurnOpen {
    fn drop(&mut self) {
        OPEN_TURNS.fetch_sub(1, Ordering::SeqCst);
    }
}

/// `initialize` metadata from the script (advertises steering when it says so).
pub(crate) fn initialize_meta(script: &Script) -> Option<Meta> {
    script.initialize_meta.clone()
}

pub(crate) async fn handle(
    request: SteeringRequest,
    responder: agent_client_protocol::v1::Responder<SteeringResponse>,
    cx: agent_client_protocol::v1::ConnectionTo<Client>,
) -> Result<()> {
    if OPEN_TURNS.load(Ordering::SeqCst) == 0 {
        return responder.respond(response(STEERING_PROMPT_REQUIRED));
    }
    let text = prompt_blocks_text(&request.prompt);
    crate::append_env_bytes("FAKE_ACP_STEER_LOG", format!("{text}\n").as_bytes());
    notify_text_chunk(&cx, &request.session_id, &format!("steered: {text}"), true)?;
    responder.respond(response(STEERING_INJECTED))
}

fn response(outcome: &str) -> SteeringResponse {
    SteeringResponse {
        outcome: outcome.to_owned(),
        reason: None,
    }
}
