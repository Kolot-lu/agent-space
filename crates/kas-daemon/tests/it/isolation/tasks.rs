//! Isolation rows for tasks, review, checkpoints and questions.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use super::run::{Case, Role, id_case};
use super::setup::World;
use serde_json::json;

/// Coordinator task tools plus worker `get_task_context`.
pub(crate) fn cases(world: &World) -> Vec<Case> {
    let task = world.task.as_str();
    let mut rows = vec![
        id_case(
            "update_task",
            "update_task",
            Role::Coord,
            "task",
            task,
            json!({"command": "start"}),
        ),
        id_case(
            "get_task_review",
            "get_task_review",
            Role::Coord,
            "task",
            task,
            json!({}),
        ),
        id_case(
            "get_task_context",
            "get_task_context",
            Role::Coord,
            "task_id",
            task,
            json!({}),
        ),
        id_case(
            "get_task_context_worker",
            "get_task_context",
            Role::Worker,
            "task_id",
            task,
            json!({}),
        ),
        id_case(
            "set_task_plan",
            "set_task_plan",
            Role::Coord,
            "task",
            task,
            json!({}),
        ),
        id_case(
            "assign_foreign_task",
            "assign_task",
            Role::Coord,
            "task",
            task,
            json!({}),
        ),
        assign_foreign_agent(world),
        id_case(
            "answer_question",
            "answer_question",
            Role::Coord,
            "id",
            world.question.as_str(),
            json!({"answer": "no"}),
        ),
        id_case(
            "escalate_question",
            "escalate_question",
            Role::Coord,
            "id",
            world.question.as_str(),
            json!({}),
        ),
        answer_with_foreign_record(world),
        id_case(
            "answer_permission",
            "answer_permission",
            Role::Coord,
            "id",
            world.permission.as_str(),
            json!({"choice": "allow"}),
        ),
    ];
    rows.extend(checkpoint_rows(task));
    rows
}

fn assign_foreign_agent(world: &World) -> Case {
    let missing = uuid::Uuid::new_v4().to_string();
    Case {
        name: "assign_foreign_agent",
        tool: "assign_task",
        role: Role::Coord,
        foreign: json!({"task": world.a_task, "agent": world.b.worker.id.as_str()}),
        missing: json!({"task": world.a_task, "agent": missing}),
        foreign_id: world.b.worker.id.as_str().to_owned(),
        missing_id: missing,
        require_not_found: true,
    }
}

fn answer_with_foreign_record(world: &World) -> Case {
    let missing = uuid::Uuid::new_v4().to_string();
    Case {
        name: "answer_question_foreign_record",
        tool: "answer_question",
        role: Role::Coord,
        foreign: json!({
            "id": world.a_question,
            "answer": "from record",
            "record": world.record,
        }),
        missing: json!({
            "id": world.a_question,
            "answer": "from record",
            "record": missing,
        }),
        foreign_id: world.record.clone(),
        missing_id: missing,
        require_not_found: true,
    }
}

fn checkpoint_rows(task: &str) -> Vec<Case> {
    vec![
        id_case(
            "list_checkpoints",
            "list_checkpoints",
            Role::Coord,
            "task",
            task,
            json!({}),
        ),
        id_case(
            "create_checkpoint",
            "create_checkpoint",
            Role::Coord,
            "task",
            task,
            json!({"label": "iso"}),
        ),
        id_case(
            "get_checkpoint_diff",
            "get_checkpoint_diff",
            Role::Coord,
            "task",
            task,
            json!({"number": 1}),
        ),
        id_case(
            "rollback_task",
            "rollback_task",
            Role::Coord,
            "task",
            task,
            json!({"number": 1}),
        ),
    ]
}
