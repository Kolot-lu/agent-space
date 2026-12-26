//! Apply sequence, drain, force, cancel and the `WhenIdle` trigger.

use super::support::{CURRENT, NEXT, fixture};
use kas_app::{
    AppError, BackupReason, BackupStore, InstallMode, ProjectScope, RecordPhase, UpdateOutcome,
    UpdatePhase, UpdateSettings,
};

#[tokio::test]
async fn apply_rejects_unknown_versions_and_wrong_phases() {
    let fx = fixture().await;
    let early = fx.service.apply(NEXT, false).await;
    assert!(matches!(early, Err(AppError::Validation(_))));
    fx.ready().await;
    let wrong = fx.service.apply("9.9.9", false).await;
    assert!(matches!(wrong, Err(AppError::Validation(_))));
}

#[tokio::test]
async fn idle_apply_backs_up_writes_state_then_swaps_and_restarts() {
    let fx = fixture().await;
    fx.ready().await;
    let status = fx.service.apply(NEXT, false).await.unwrap();
    assert_eq!(status.phase, UpdatePhase::Applying);
    fx.assert_applied_calls();
    let backups = fx.backups.list().await.unwrap();
    assert_eq!(backups.len(), 1);
    assert_eq!(backups[0].reason, BackupReason::BeforeUpdate);
    let record = fx.state.current().expect("record written");
    assert_eq!(record.phase, RecordPhase::Applying);
    assert_eq!((record.from.as_str(), record.to.as_str()), (CURRENT, NEXT));
    assert_eq!(record.attempts, 0);
    assert_eq!(record.backup, backups[0].name);
    assert_eq!(record.resume.len(), 0);
}

#[tokio::test]
async fn backup_failure_aborts_and_returns_to_ready() {
    let fx = fixture().await;
    fx.ready().await;
    fx.backups.set_fail_create(true);
    let err = fx.service.apply(NEXT, false).await;
    assert!(err.is_err());
    let status = fx.service.status();
    assert!(status.error.is_some());
    assert_eq!(fx.calls().len(), 0, "no state record, swap or restart");
    fx.assert_apply_undone();
}

#[tokio::test]
async fn swap_failure_leaves_the_executable_and_no_applying_record() {
    let fx = fixture().await;
    fx.ready().await;
    fx.installer.fail_swap(true);
    assert!(fx.service.apply(NEXT, false).await.is_err());
    assert_eq!(
        fx.calls(),
        ["state:Applying", "swap:1.2.0", "state:cleared"]
    );
    assert!(matches!(
        fx.service.status().last_result.map(|result| result.outcome),
        Some(UpdateOutcome::Failed { .. })
    ));
    fx.assert_apply_undone();
}

#[tokio::test]
async fn busy_agent_keeps_the_drain_open_until_its_turn_ends() {
    let fx = fixture().await;
    let agent = fx.busy_agent("runner").await;
    fx.ready().await;
    let status = fx.service.apply(NEXT, false).await.unwrap();
    assert_eq!(status.phase, UpdatePhase::Draining);
    assert_eq!(status.waiting_for, vec![agent.id()]);
    assert_eq!(fx.calls().len(), 0);
    fx.service.tick().await;
    assert_eq!(fx.service.status().phase, UpdatePhase::Draining);

    fx.finish_turn(&agent).await;
    fx.service.tick().await;
    assert_eq!(fx.service.status().phase, UpdatePhase::Applying);
    let record = fx.state.current().unwrap();
    assert_eq!(record.resume.len(), 1);
    assert_eq!(record.resume[0].agent_id, agent.id());
    assert_eq!(Some(&record.resume[0].session_id), agent.session_id());
}

#[tokio::test]
async fn force_pauses_agents_and_applies() {
    let fx = fixture().await;
    let agent = fx.draining_with("runner").await;
    let status = fx.service.apply(NEXT, true).await.unwrap();
    assert_eq!(status.phase, UpdatePhase::Applying);
    assert_eq!(
        fx.connector.session(agent.id()).unwrap().record().cancels,
        1
    );
    fx.assert_applied_calls();
}

#[tokio::test]
async fn cancel_leaves_the_drain_and_allows_new_work() {
    let fx = fixture().await;
    let agent = fx.draining_with("runner").await;
    let blocked = fx
        .agents
        .send_input(ProjectScope::Owner, agent.id(), "x".into())
        .await;
    assert!(matches!(blocked, Err(AppError::Busy(_))));
    let status = fx.service.cancel().await.unwrap();
    assert_eq!(status.phase, UpdatePhase::Ready);
    assert_eq!(status.waiting_for.len(), 0);
    assert!(!fx.agents.is_draining());
    fx.finish_turn(&agent).await;
    fx.agents
        .send_input(ProjectScope::Owner, agent.id(), "x".into())
        .await
        .unwrap();
}

#[tokio::test]
async fn when_idle_applies_after_two_quiet_minutes() {
    let fx = fixture().await;
    fx.ready().await;
    assert_eq!(
        fx.tick_after(0).await,
        UpdatePhase::Ready,
        "idle clock just started"
    );
    assert_eq!(fx.tick_after(119).await, UpdatePhase::Ready);
    assert_eq!(fx.tick_after(1).await, UpdatePhase::Applying);
    fx.assert_applied_calls();
}

#[tokio::test]
async fn a_busy_agent_restarts_the_idle_clock() {
    let fx = fixture().await;
    let agent = fx.busy_agent("runner").await;
    fx.ready().await;
    fx.tick_after(0).await;
    assert_eq!(
        fx.tick_after(600).await,
        UpdatePhase::Ready,
        "busy the whole time"
    );
    fx.finish_turn(&agent).await;
    fx.tick_after(0).await;
    assert_eq!(fx.tick_after(119).await, UpdatePhase::Ready);
    assert_eq!(fx.tick_after(1).await, UpdatePhase::Applying);
}

#[tokio::test]
async fn manual_mode_never_applies_on_its_own() {
    let fx = fixture().await;
    fx.service
        .set_settings(UpdateSettings {
            check: true,
            install: InstallMode::Manual,
        })
        .await
        .unwrap();
    fx.ready().await;
    for _ in 0..5 {
        fx.advance(600);
        fx.service.tick().await;
    }
    assert_eq!(fx.service.status().phase, UpdatePhase::Ready);
    assert_eq!(fx.calls().len(), 0);
}

#[tokio::test]
async fn restart_failure_ends_the_drain_and_reports_the_error() {
    let fx = fixture().await;
    fx.ready().await;
    fx.installer.fail_restart(true);
    assert!(fx.service.apply(NEXT, false).await.is_err());
    let status = fx.service.status();
    assert_eq!(status.phase, UpdatePhase::Ready);
    assert!(status.error.is_some_and(|error| error.contains("service")));
    assert!(!fx.agents.is_draining(), "new work is accepted again");
}

#[tokio::test]
async fn cancel_pending_apply_resets_the_phase_but_keeps_the_drain() {
    let fx = fixture().await;
    let _agent = fx.draining_with("runner").await;
    assert_eq!(fx.phase(), UpdatePhase::Draining);
    fx.service.cancel_pending_apply();
    assert_eq!(fx.phase(), UpdatePhase::Idle);
    assert!(fx.agents.is_draining());
    fx.service.tick().await;
    assert_eq!(fx.calls().len(), 0, "the tick no longer applies");
}
