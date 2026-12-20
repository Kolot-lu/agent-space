//! Isolation rows for plan nodes, phases and memory records.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use super::run::{Case, Role, id_case};
use super::setup::World;
use serde_json::json;

/// Plan and memory tools that take B's ids.
pub(crate) fn cases(world: &World) -> Vec<Case> {
    let node = world.node.as_str();
    let phase = world.phase.as_str();
    let record = world.record.as_str();
    vec![
        id_case(
            "get_plan_node",
            "get_plan_node",
            Role::Coord,
            "id",
            node,
            json!({}),
        ),
        id_case(
            "get_plan_node_worker",
            "get_plan_node",
            Role::Worker,
            "id",
            node,
            json!({}),
        ),
        id_case(
            "delete_plan_node",
            "delete_plan_node",
            Role::Coord,
            "id",
            node,
            json!({"cascade": true}),
        ),
        id_case(
            "get_phase",
            "get_phase",
            Role::Coord,
            "id",
            phase,
            json!({}),
        ),
        upsert_foreign_node(world),
        upsert_foreign_repo(world),
        upsert_foreign_decision(world),
        id_case(
            "get_memory_record",
            "get_memory_record",
            Role::Coord,
            "id",
            record,
            json!({}),
        ),
        id_case(
            "get_memory_record_worker",
            "get_memory_record",
            Role::Worker,
            "id",
            record,
            json!({}),
        ),
        id_case(
            "supersede",
            "supersede",
            Role::Coord,
            "record_id",
            record,
            json!({"new_body": "nope"}),
        ),
        id_case(
            "retire_memory",
            "retire_memory",
            Role::Coord,
            "record_id",
            record,
            json!({}),
        ),
        remember_foreign_task(world),
        remember_foreign_record(world),
    ]
}

fn upsert_foreign_node(world: &World) -> Case {
    let missing = uuid::Uuid::new_v4().to_string();
    Case {
        name: "upsert_plan_node_foreign_id",
        tool: "upsert_plan_node",
        role: Role::Coord,
        foreign: json!({"id": world.node, "kind": "product", "title": "Nope"}),
        missing: json!({"id": missing, "kind": "product", "title": "Nope"}),
        foreign_id: world.node.clone(),
        missing_id: missing,
        require_not_found: true,
    }
}

fn upsert_foreign_repo(world: &World) -> Case {
    let missing = uuid::Uuid::new_v4().to_string();
    Case {
        name: "upsert_plan_node_foreign_repo",
        tool: "upsert_plan_node",
        role: Role::Coord,
        foreign: json!({
            "kind": "area",
            "title": "StolenRepo",
            "parent": world.a_node,
            "repo": world.b.repo,
        }),
        missing: json!({
            "kind": "area",
            "title": "StolenRepo",
            "parent": world.a_node,
            "repo": missing,
        }),
        foreign_id: world.b.repo.clone(),
        missing_id: missing,
        require_not_found: true,
    }
}

fn upsert_foreign_decision(world: &World) -> Case {
    let missing = uuid::Uuid::new_v4().to_string();
    Case {
        name: "upsert_plan_node_foreign_decision",
        tool: "upsert_plan_node",
        role: Role::Coord,
        foreign: json!({
            "kind": "area",
            "title": "StolenDecision",
            "parent": world.a_node,
            "decisions": [world.record],
        }),
        missing: json!({
            "kind": "area",
            "title": "StolenDecision",
            "parent": world.a_node,
            "decisions": [missing.clone()],
        }),
        foreign_id: world.record.clone(),
        missing_id: missing,
        require_not_found: true,
    }
}

fn remember_foreign_task(world: &World) -> Case {
    let missing = uuid::Uuid::new_v4().to_string();
    Case {
        name: "remember_foreign_task",
        tool: "remember",
        role: Role::Coord,
        foreign: json!({
            "kind": "fact",
            "title": "link-task",
            "body": "x",
            "links": [{"type": "task", "task": world.task}],
        }),
        missing: json!({
            "kind": "fact",
            "title": "link-task",
            "body": "x",
            "links": [{"type": "task", "task": missing}],
        }),
        foreign_id: world.task.clone(),
        missing_id: missing,
        require_not_found: true,
    }
}

fn remember_foreign_record(world: &World) -> Case {
    let missing = uuid::Uuid::new_v4().to_string();
    Case {
        name: "remember_foreign_record",
        tool: "remember",
        role: Role::Worker,
        foreign: json!({
            "kind": "fact",
            "title": "link-record",
            "body": "x",
            "links": [{"type": "record", "record": world.record}],
        }),
        missing: json!({
            "kind": "fact",
            "title": "link-record",
            "body": "x",
            "links": [{"type": "record", "record": missing}],
        }),
        foreign_id: world.record.clone(),
        missing_id: missing,
        require_not_found: true,
    }
}
