//! List tools called by A must not contain any of B's ids.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use super::setup::World;
use serde_json::json;

/// Coordinator and worker list tools stay inside project A.
pub(crate) async fn assert_lists_hide_b(world: &mut World) {
    let hidden = b_ids(world);
    let coord = world.a.coord_token.clone();
    let worker = world.a.worker_token.clone();
    for (token, tool, args) in list_calls() {
        let bearer = if token == "coord" { &coord } else { &worker };
        let text = world.mcp_ok(bearer, tool, args).await;
        for id in &hidden {
            assert!(
                !text.contains(id),
                "{tool} leaked {id} into A's listing: {text}"
            );
        }
    }
}

fn b_ids(world: &World) -> Vec<String> {
    vec![
        world.b.coord.id.as_str().to_owned(),
        world.b.worker.id.as_str().to_owned(),
        world.task.clone(),
        world.message.clone(),
        world.question.clone(),
        world.permission.clone(),
        world.running.clone(),
        world.queued.clone(),
        world.attachment.clone(),
        world.rule.clone(),
        world.record.clone(),
        world.node.clone(),
        world.phase.clone(),
        world.changeset.clone(),
        world.b.repo.clone(),
        world.secret.clone(),
        "BETA_TOKEN".into(),
    ]
}

fn list_calls() -> Vec<(&'static str, &'static str, serde_json::Value)> {
    vec![
        ("coord", "list_agents", json!({})),
        ("worker", "list_agents", json!({})),
        ("coord", "list_tasks", json!({})),
        ("worker", "list_tasks", json!({})),
        ("coord", "list_messages", json!({})),
        ("coord", "list_questions", json!({})),
        ("coord", "list_commands", json!({"finished": true})),
        ("worker", "list_commands", json!({"finished": true})),
        ("coord", "list_attachments", json!({})),
        ("worker", "list_attachments", json!({})),
        ("coord", "get_rules", json!({})),
        ("worker", "get_rules", json!({})),
        ("coord", "list_permission_requests", json!({})),
        ("coord", "list_secrets", json!({})),
        ("worker", "list_secrets", json!({})),
    ]
}
