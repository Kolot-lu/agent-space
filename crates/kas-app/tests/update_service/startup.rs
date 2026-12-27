//! Startup decision, confirmation, rollback bookkeeping and the resume step.

use super::support::{CURRENT, NEXT, fixture};
use kas_app::testing::{FakeStateFile, UpdateLog};
use kas_app::{
    ProjectScope, RECORD_FORMAT, RecordPhase, ResumeEntry, StartupAction, UpdateOutcome,
    UpdatePhase, UpdateRecord, UpdateSettingsStore, mark_rolled_back, on_startup, on_store_failure,
};
use kas_domain::{AgentStatus, SessionId};

fn record(phase: RecordPhase, attempts: u32) -> UpdateRecord {
    UpdateRecord {
        format: RECORD_FORMAT,
        from: CURRENT.to_owned(),
        to: NEXT.to_owned(),
        phase,
        attempts,
        backup: "kas-before-update.db".to_owned(),
        resume: Vec::new(),
        started_at: 1_798_000_000,
        reason: None,
    }
}

fn state_with(record: Option<UpdateRecord>) -> FakeStateFile {
    let state = FakeStateFile::new(UpdateLog::default());
    state.put(record);
    state
}

#[tokio::test]
async fn no_record_or_terminal_record_is_a_normal_start() {
    assert_eq!(
        on_startup(&state_with(None)).await.unwrap(),
        StartupAction::Normal
    );
    for phase in [RecordPhase::Confirmed, RecordPhase::RolledBack] {
        let state = state_with(Some(record(phase, 0)));
        assert_eq!(on_startup(&state).await.unwrap(), StartupAction::Normal);
        assert_eq!(
            state.current().unwrap().attempts,
            0,
            "terminal records are not counted"
        );
    }
}

#[tokio::test]
async fn applying_counts_the_attempt_first_and_watches() {
    let state = state_with(Some(record(RecordPhase::Applying, 0)));
    assert_eq!(on_startup(&state).await.unwrap(), StartupAction::Watch);
    assert_eq!(state.current().unwrap().attempts, 1);
    assert_eq!(on_startup(&state).await.unwrap(), StartupAction::Watch);
    assert_eq!(state.current().unwrap().attempts, 2);
}

#[tokio::test]
async fn third_failed_start_rolls_back() {
    let state = state_with(Some(record(RecordPhase::Applying, 2)));
    let action = on_startup(&state).await.unwrap();
    assert!(
        matches!(action, StartupAction::Rollback { .. }),
        "{action:?}"
    );
    assert_eq!(state.current().unwrap().attempts, 3);
}

#[tokio::test]
async fn store_failure_rolls_back_only_while_applying() {
    let applying = state_with(Some(record(RecordPhase::Applying, 1)));
    let action = on_store_failure(&applying, "no such column").await.unwrap();
    match action {
        StartupAction::Rollback { reason } => assert!(reason.contains("no such column")),
        other => panic!("expected rollback, got {other:?}"),
    }
    for state in [
        state_with(None),
        state_with(Some(record(RecordPhase::Confirmed, 1))),
        state_with(Some(record(RecordPhase::RolledBack, 1))),
    ] {
        assert_eq!(
            on_store_failure(&state, "boom").await.unwrap(),
            StartupAction::Normal
        );
    }
}

#[tokio::test]
async fn mark_rolled_back_is_terminal_and_keeps_the_reason() {
    let state = state_with(Some(record(RecordPhase::Applying, 3)));
    let marked = mark_rolled_back(&state, "crashed").await.unwrap().unwrap();
    assert_eq!(marked.phase, RecordPhase::RolledBack);
    assert_eq!(marked.reason.as_deref(), Some("crashed"));
    assert_eq!(state.current().unwrap(), marked);
    assert_eq!(on_startup(&state).await.unwrap(), StartupAction::Normal);
}

#[tokio::test]
async fn confirm_closes_the_record_and_reports_applied() {
    let fx = fixture().await;
    fx.state.put(Some(record(RecordPhase::Applying, 1)));
    fx.service.confirm().await.unwrap();
    assert_eq!(fx.state.current().unwrap().phase, RecordPhase::Confirmed);
    assert_eq!(fx.calls(), ["state:Confirmed", "cleanup"]);
    let status = fx.service.status();
    assert_eq!(status.phase, UpdatePhase::Idle);
    let result = status.last_result.unwrap();
    assert_eq!(result.outcome, UpdateOutcome::Applied);
    assert_eq!((result.from.as_str(), result.to.as_str()), (CURRENT, NEXT));
}

#[tokio::test]
async fn confirm_ignores_non_applying_records() {
    let fx = fixture().await;
    fx.service.confirm().await.unwrap();
    fx.state.put(Some(record(RecordPhase::RolledBack, 3)));
    fx.service.confirm().await.unwrap();
    assert_eq!(fx.calls().len(), 0);
    assert!(fx.service.status().last_result.is_none());
}

#[tokio::test]
async fn after_restart_resumes_sleeping_agents_and_confirm_lists_the_rest() {
    let fx = fixture().await;
    let asleep = fx.busy_agent("worker-a").await;
    let idle = fx.busy_agent("worker-b").await;
    fx.finish_turn(&idle).await;
    fx.finish_turn(&asleep).await;
    fx.agents
        .sleep(ProjectScope::Owner, asleep.id())
        .await
        .unwrap();
    let entry = |id, agent: &kas_domain::Agent| ResumeEntry {
        agent_id: id,
        session_id: agent
            .session_id()
            .cloned()
            .unwrap_or_else(|| SessionId::new("s").unwrap()),
    };
    let mut rec = record(RecordPhase::Applying, 1);
    rec.resume = vec![entry(asleep.id(), &asleep), entry(idle.id(), &idle)];
    fx.state.put(Some(rec));

    fx.service.after_restart().await.unwrap();
    let row = fx
        .agents
        .get(ProjectScope::Owner, asleep.id())
        .await
        .unwrap();
    assert_ne!(row.status(), &AgentStatus::Asleep, "resumed");
    assert!(
        fx.state.current().unwrap().resume.is_empty(),
        "list consumed"
    );

    fx.service.confirm().await.unwrap();
    let result = fx.service.status().last_result.unwrap();
    assert_eq!(result.not_resumed, vec![idle.id()]);
    // A second start does not prompt again.
    fx.service.after_restart().await.unwrap();
}

#[tokio::test]
async fn rollback_result_is_recorded_and_the_version_is_skipped() {
    let fx = fixture().await;
    fx.state.put(Some(record(RecordPhase::Applying, 3)));
    mark_rolled_back(fx.state.as_ref(), "migration failed")
        .await
        .unwrap();
    fx.service.after_restart().await.unwrap();

    let result = fx.service.status().last_result.unwrap();
    assert_eq!(
        result.outcome,
        UpdateOutcome::RolledBack {
            reason: "migration failed".to_owned()
        }
    );
    assert_eq!(
        fx.settings.load().await.unwrap().skipped_version.as_deref(),
        Some(NEXT)
    );

    fx.feed.offer(Some(NEXT));
    let status = fx.service.check().await.unwrap();
    assert_eq!(
        status.phase,
        UpdatePhase::Idle,
        "the failed version is not offered again"
    );
}
