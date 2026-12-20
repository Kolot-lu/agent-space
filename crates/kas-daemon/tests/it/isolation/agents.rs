//! Isolation rows for agent control and mailbox send.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use super::run::{Case, Role, id_case};
use super::setup::World;
use serde_json::json;

/// Coordinator rows that name B's worker or coordinator.
pub(crate) fn cases(world: &World) -> Vec<Case> {
    let worker = world.b.worker.id.as_str();
    let coord = world.b.coord.id.as_str();
    vec![
        id_case(
            "pause_agent",
            "pause_agent",
            Role::Coord,
            "agent",
            worker,
            json!({}),
        ),
        id_case(
            "resume_agent",
            "resume_agent",
            Role::Coord,
            "agent",
            worker,
            json!({}),
        ),
        id_case(
            "stop_agent",
            "stop_agent",
            Role::Coord,
            "agent",
            worker,
            json!({}),
        ),
        id_case(
            "send_input",
            "send_input",
            Role::Coord,
            "agent",
            worker,
            json!({"text": "nope"}),
        ),
        id_case(
            "get_agent_output",
            "get_agent_output",
            Role::Coord,
            "agent",
            worker,
            json!({}),
        ),
        id_case(
            "get_agent_activity",
            "get_agent_activity",
            Role::Coord,
            "agent",
            worker,
            json!({}),
        ),
        id_case(
            "set_permission_mode",
            "set_permission_mode",
            Role::Coord,
            "agent",
            worker,
            json!({"mode": "manual"}),
        ),
        id_case(
            "resume_agent_now",
            "resume_agent_now",
            Role::Coord,
            "agent",
            worker,
            json!({}),
        ),
        id_case(
            "send_message_coord",
            "send_message",
            Role::Coord,
            "to",
            worker,
            json!({"kind": "note", "subject": "x", "body": "y"}),
        ),
        id_case(
            "send_message_worker",
            "send_message",
            Role::Worker,
            "to",
            coord,
            json!({"kind": "note", "subject": "x", "body": "y"}),
        ),
    ]
}
