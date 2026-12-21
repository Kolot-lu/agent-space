//! Daemon E2E: billed turns, usage summaries, budgets, spawn refusal and MCP `get_usage`.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod boot;
mod steps;

const TURN_TOKENS: u64 = 50;

#[tokio::test]
async fn usage_over_the_wire_and_mcp() {
    let mut boot = boot::boot().await;
    let worker = boot.spawn_worker("hand").await;
    let task = boot.create_and_assign(&worker).await;
    boot.send_usage_turn(&worker).await;
    boot.wait_idle(&worker).await;

    assert_summary_has_task_and_role(&mut boot, &task).await;

    boot.save_task_budget(&task, TURN_TOKENS.saturating_sub(1))
        .await;
    boot.send_usage_turn(&worker).await;
    boot.wait_paused(&worker).await;
    boot.assert_budget_announced().await;

    boot.save_role_budget(1).await;
    boot.assert_spawn_refused().await;
    boot.assert_mcp_get_usage().await;
}

async fn assert_summary_has_task_and_role(boot: &mut boot::Boot, task: &str) {
    let by_task = boot.summary(kas_protocol::UsageGroupDto::Task).await;
    assert!(
        by_task.rows.iter().any(|row| {
            row.key == task && row.tokens.input.saturating_add(row.tokens.output) >= TURN_TOKENS
        }),
        "{by_task:?}"
    );
    let by_role = boot.summary(kas_protocol::UsageGroupDto::Role).await;
    assert!(
        by_role.rows.iter().any(|row| {
            row.key == "core" && row.tokens.input.saturating_add(row.tokens.output) >= TURN_TOKENS
        }),
        "{by_role:?}"
    );
}
