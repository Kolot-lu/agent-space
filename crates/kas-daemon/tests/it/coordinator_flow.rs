//! End-to-end coordinator loop through the real composed daemon and scripted fake provider.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::VecDeque;

/// Full coordinator loop: plan two tasks, spawn workers, relay a mailbox message, answer a
/// permission, complete both tasks, and check worker-token negatives.
#[tokio::test]
async fn coordinator_plans_spawns_relays_and_finishes_two_tasks() {
    let ui_token = "ui-token";
    let data = tempfile::tempdir().expect("data dir");
    let script_path = data.path().join("flow-script.json");
    crate::common::write_flow_script(&script_path);

    let (relay, mut ws) =
        crate::common::connect_relay(data.path().to_path_buf(), ui_token, script_path).await;
    let (_git, project_id) = crate::common::create_project(&mut ws, "Demo").await;
    let mut backlog = VecDeque::new();
    let mut req = 1u32;

    let (coord_token, _coordinator) =
        crate::common::start_coordinator(&mut ws, &project_id, &mut req, &mut backlog).await;
    let ids = crate::common::plan_spawn_and_capture_tokens(
        &relay,
        &mut ws,
        &project_id,
        &coord_token,
        &mut req,
        &mut backlog,
    )
    .await;

    crate::common::assert_workers_see_own_tasks(&relay, &ids).await;
    crate::common::exchange_contract_while_busy(&relay, &mut ws, &ids, &mut req, &mut backlog)
        .await;
    crate::common::answer_worker_permission(
        &relay,
        &mut ws,
        &project_id,
        &coord_token,
        &ids,
        &mut req,
        &mut backlog,
    )
    .await;
    crate::common::complete_and_assert_review(
        &relay,
        &mut ws,
        &project_id,
        &coord_token,
        &ids,
        &mut req,
        &mut backlog,
    )
    .await;
    crate::common::assert_worker_negatives(&relay, &mut ws, &ids, &mut req, &mut backlog).await;
}
