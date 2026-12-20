//! Isolation rows for the heavy-command queue.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use super::run::{Case, Role, id_case};
use super::setup::World;
use serde_json::json;

/// Command tools for coordinator and, where shared, the worker.
pub(crate) fn cases(world: &World) -> Vec<Case> {
    let running = world.running.as_str();
    let queued = world.queued.as_str();
    let mut rows = Vec::new();
    for (role, suffix) in [(Role::Coord, "coord"), (Role::Worker, "worker")] {
        rows.push(id_case(
            leak_name("command_status", suffix),
            "command_status",
            role,
            "id",
            running,
            json!({}),
        ));
        rows.push(id_case(
            leak_name("command_output", suffix),
            "command_output",
            role,
            "id",
            running,
            json!({}),
        ));
        rows.push(id_case(
            leak_name("kill_command", suffix),
            "kill_command",
            role,
            "id",
            running,
            json!({}),
        ));
    }
    rows.push(id_case(
        "cancel_command",
        "cancel_command",
        Role::Coord,
        "id",
        queued,
        json!({}),
    ));
    rows.push(id_case(
        "move_command_to_front",
        "move_command_to_front",
        Role::Coord,
        "id",
        queued,
        json!({}),
    ));
    rows
}

fn leak_name(tool: &'static str, suffix: &str) -> &'static str {
    match (tool, suffix) {
        ("command_status", "coord") => "command_status_coord",
        ("command_status", _) => "command_status_worker",
        ("command_output", "coord") => "command_output_coord",
        ("command_output", _) => "command_output_worker",
        ("kill_command", "coord") => "kill_command_coord",
        _ => "kill_command_worker",
    }
}
