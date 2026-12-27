//! [`AutonomyService`] stop conditions, hooks and notifications.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod fx;

use fx::{
    Fx, assert_running, assert_stop_once, assert_stopped, fixture, snapshot, started_task,
    submit_completed, submit_failed,
};
use kas_app::ProjectScope;
use kas_domain::{
    AutonomyMode, AutonomyPolicy, AutonomyStopReason, Budget, TaskCommand, TaskId, TokenUsage,
};
use std::time::Duration;

#[tokio::test]
async fn three_failed_reports_stop_repeated_failures() {
    let fx = fixture().await;
    let task = started_task(&fx, "failing").await;
    for _ in 0..3 {
        submit_failed(&fx, task).await;
    }
    assert_stopped(&fx, |reason| {
        matches!(
            reason,
            AutonomyStopReason::RepeatedFailures { count: 3, .. }
        )
    })
    .await;
    assert_stop_once(&fx).await;
    fx.autonomy.pause(fx.project).await.expect("pause again");
    assert_stop_once(&fx).await;
}

#[tokio::test]
async fn completed_report_resets_failure_counter() {
    let fx = fixture().await;
    let task = started_task(&fx, "reset").await;
    submit_failed(&fx, task).await;
    submit_failed(&fx, task).await;
    submit_completed(&fx, task).await;
    submit_failed(&fx, task).await;
    submit_failed(&fx, task).await;
    assert_running(&fx).await;
}

#[tokio::test]
async fn send_back_counts_as_failure() {
    let fx = fixture().await;
    let task = started_task(&fx, "review").await;
    fx.tasks
        .apply(ProjectScope::Owner, task, TaskCommand::SubmitForReview)
        .await
        .expect("review");
    for _ in 0..3 {
        fx.review
            .send_back(ProjectScope::Owner, task, "please fix".into())
            .await
            .expect("send back");
        fx.tasks
            .apply(ProjectScope::Owner, task, TaskCommand::SubmitForReview)
            .await
            .expect("review again");
    }
    assert_stopped(&fx, |reason| {
        matches!(
            reason,
            AutonomyStopReason::RepeatedFailures { count: 3, .. }
        )
    })
    .await;
}

#[tokio::test]
async fn token_budget_stops_and_reports_use() {
    let fx = fixture().await;
    set_budget(&fx, AutonomyMode::Auto, Some(100), None).await;
    let mut agent = fx
        .deps
        .agents
        .get(fx.worker)
        .await
        .expect("load")
        .expect("agent");
    agent.record_usage(TokenUsage {
        input: 120,
        output: 0,
        cache_read: 0,
        cache_write: 0,
    });
    fx.deps.agents.save(&agent).await.expect("save");
    fx.autonomy
        .check_budget(fx.project, true)
        .await
        .expect("budget");
    assert_stopped(&fx, |reason| {
        matches!(
            reason,
            AutonomyStopReason::BudgetTokens {
                used: 120,
                limit: 100
            }
        )
    })
    .await;
    assert_eq!(snapshot(&fx).await.tokens_used, 120);
}

#[tokio::test]
async fn tokens_of_a_removed_agent_still_count() {
    let fx = fixture().await;
    set_budget(&fx, AutonomyMode::Auto, Some(100), None).await;
    let mut agent = fx
        .deps
        .agents
        .get(fx.worker)
        .await
        .expect("load")
        .expect("agent");
    agent.record_usage(TokenUsage {
        input: 40,
        output: 0,
        cache_read: 0,
        cache_write: 0,
    });
    if !agent.status().is_terminal() {
        agent.apply(kas_domain::AgentCommand::Stop).expect("stop");
    }
    agent.remove(fx.deps.clock.now()).expect("remove");
    fx.deps.agents.save(&agent).await.expect("save");

    assert_eq!(snapshot(&fx).await.tokens_used, 40);
}

#[tokio::test]
async fn time_budget_stops_and_resume_resets_clock() {
    let fx = fixture().await;
    set_budget(&fx, AutonomyMode::Manual, None, Some(2)).await;
    fx.clock.advance(Duration::from_secs(120));
    fx.autonomy
        .check_budget(fx.project, true)
        .await
        .expect("budget");
    assert_stopped(&fx, |reason| {
        matches!(reason, AutonomyStopReason::BudgetTime { minutes: 2 })
    })
    .await;
    fx.autonomy.resume(fx.project).await.expect("resume");
    assert_running(&fx).await;
    assert_eq!(snapshot(&fx).await.minutes_used, 0);
}

#[tokio::test]
async fn pause_resume_resets_counters() {
    let fx = fixture().await;
    let task = started_task(&fx, "pause").await;
    submit_failed(&fx, task).await;
    submit_failed(&fx, task).await;
    fx.autonomy.pause(fx.project).await.expect("pause");
    fx.autonomy.resume(fx.project).await.expect("resume");
    submit_failed(&fx, task).await;
    submit_failed(&fx, task).await;
    assert_running(&fx).await;
}

#[tokio::test]
async fn coordinator_report_ends_with_guidance() {
    let fx = fixture().await;
    let task = started_task(&fx, "guide").await;
    submit_completed(&fx, task).await;
    let inbox = fx
        .mailbox
        .inbox(fx.coordinator, false)
        .await
        .expect("inbox");
    assert!(
        inbox[0]
            .body()
            .contains("autonomy: manual — propose the next task to the user, don't start it"),
        "{}",
        inbox[0].body()
    );
}

#[tokio::test]
async fn permission_unanswerable_stops_once() {
    let fx = fixture().await;
    let request = kas_domain::PermissionRequestId::from_uuid(fx.deps.ids.next_uuid());
    fx.autonomy
        .permission_unanswerable(fx.project, request)
        .await
        .expect("stop");
    fx.autonomy
        .permission_unanswerable(fx.project, request)
        .await
        .expect("again");
    assert_stopped(&fx, |reason| {
        matches!(reason, AutonomyStopReason::UnanswerablePermission { .. })
    })
    .await;
    assert_stop_once(&fx).await;
}

async fn finish_task(fx: &Fx, task: TaskId) {
    fx.tasks
        .apply(ProjectScope::Owner, task, TaskCommand::SubmitForReview)
        .await
        .expect("review");
    fx.review
        .approve(ProjectScope::Owner, task)
        .await
        .expect("approve");
}

async fn set_budget(
    fx: &Fx,
    mode: AutonomyMode,
    max_tokens: Option<u64>,
    max_minutes: Option<u32>,
) {
    fx.autonomy
        .set_policy(
            fx.project,
            AutonomyPolicy::new(
                mode,
                3,
                Budget {
                    max_tokens,
                    max_minutes,
                },
            )
            .expect("policy"),
        )
        .await
        .expect("set");
}

#[tokio::test]
async fn semi_last_phase_task_stops_phase_finished() {
    let fx = fixture().await;
    fx.autonomy
        .set_policy(
            fx.project,
            AutonomyPolicy::new(AutonomyMode::Semi, 3, Budget::default()).expect("policy"),
        )
        .await
        .expect("set");
    let phase_a = kas_domain::PhaseId::from_uuid(fx.deps.ids.next_uuid());
    let phase_b = kas_domain::PhaseId::from_uuid(fx.deps.ids.next_uuid());
    let first = started_task(&fx, "phase-a").await;
    let second = started_task(&fx, "phase-b").await;
    let mut task_a = fx.deps.tasks.get(first).await.expect("get").expect("task");
    task_a.set_phase(Some(phase_a));
    fx.deps.tasks.save(&task_a).await.expect("save");
    let mut task_b = fx.deps.tasks.get(second).await.expect("get").expect("task");
    task_b.set_phase(Some(phase_b));
    fx.deps.tasks.save(&task_b).await.expect("save");
    finish_task(&fx, first).await;
    assert_stopped(
        &fx,
        |reason| matches!(reason, AutonomyStopReason::PhaseFinished { phase } if *phase == phase_a),
    )
    .await;
}

#[tokio::test]
async fn all_tasks_done_stops_plan_finished() {
    let fx = fixture().await;
    let task = started_task(&fx, "only").await;
    finish_task(&fx, task).await;
    assert_stopped(&fx, |reason| {
        matches!(reason, AutonomyStopReason::PlanFinished)
    })
    .await;
}
