//! Startup decisions, health confirmation and rollback with real files.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::flow::{CURRENT, NEXT, Rig, good_release, options_for, rig};
use kas_app::{
    RECORD_FORMAT, RecordPhase, StartupAction, UpdateOutcome, UpdatePhase, UpdateRecord,
    UpdateStateFile,
};
use kas_daemon::{
    JsonStateFile, StoreUnavailable, UpdateOptions, begin_update, store_failed, watch_health,
};

fn record(phase: RecordPhase, attempts: u32, backup: &str) -> UpdateRecord {
    UpdateRecord {
        format: RECORD_FORMAT,
        from: CURRENT.into(),
        to: NEXT.into(),
        phase,
        attempts,
        backup: backup.into(),
        resume: Vec::new(),
        started_at: 1_798_000_000,
        reason: None,
    }
}

#[tokio::test]
async fn no_record_means_a_normal_start() {
    let data = tempfile::tempdir().expect("data");
    assert_eq!(begin_update(data.path()).await, StartupAction::Normal);
}

#[tokio::test]
async fn an_applying_record_is_counted_and_watched() {
    let data = tempfile::tempdir().expect("data");
    let state = JsonStateFile::new(data.path());
    state
        .save(&record(RecordPhase::Applying, 0, "b.db"))
        .await
        .unwrap();
    assert_eq!(begin_update(data.path()).await, StartupAction::Watch);
    assert_eq!(state.load().await.unwrap().unwrap().attempts, 1);
}

#[tokio::test]
async fn a_third_failed_start_rolls_back() {
    let data = tempfile::tempdir().expect("data");
    let state = JsonStateFile::new(data.path());
    // Two failed starts are tolerated; the third, and any later one in a long crash loop, is not.
    for attempts in [2, 7] {
        state
            .save(&record(RecordPhase::Applying, attempts, "b.db"))
            .await
            .unwrap();
        assert!(matches!(
            begin_update(data.path()).await,
            StartupAction::Rollback { .. }
        ));
    }
}

#[tokio::test]
async fn terminal_records_start_normally() {
    let data = tempfile::tempdir().expect("data");
    let state = JsonStateFile::new(data.path());
    for phase in [RecordPhase::Confirmed, RecordPhase::RolledBack] {
        state.save(&record(phase, 5, "b.db")).await.unwrap();
        assert_eq!(begin_update(data.path()).await, StartupAction::Normal);
    }
}

#[tokio::test]
async fn a_database_failure_while_applying_rolls_back_but_a_bind_failure_does_not() {
    let data = tempfile::tempdir().expect("data");
    JsonStateFile::new(data.path())
        .save(&record(RecordPhase::Applying, 1, "b.db"))
        .await
        .unwrap();
    let db_failure = anyhow::anyhow!("schema 9 is broken").context(StoreUnavailable);
    assert!(matches!(
        store_failed(data.path(), &db_failure).await,
        StartupAction::Rollback { .. }
    ));
    let bind_failure = anyhow::anyhow!("address in use");
    assert_eq!(
        store_failed(data.path(), &bind_failure).await,
        StartupAction::Normal
    );
}

#[tokio::test]
async fn a_database_failure_without_an_update_is_not_rolled_back() {
    let data = tempfile::tempdir().expect("data");
    let failure = anyhow::anyhow!("corrupt").context(StoreUnavailable);
    assert_eq!(
        store_failed(data.path(), &failure).await,
        StartupAction::Normal
    );
}

async fn applied_rig() -> Rig {
    let rig = rig(good_release(&UpdateOptions::disabled().triple)).await;
    JsonStateFile::new(rig.data.path())
        .save(&record(RecordPhase::Applying, 1, "b.db"))
        .await
        .unwrap();
    rig
}

#[tokio::test]
async fn a_healthy_new_binary_is_confirmed_after_the_health_delay() {
    let rig = applied_rig().await;
    let mut changes = rig.composed.update.service.subscribe();
    watch_health(&rig.composed.update);
    loop {
        let status = changes.recv().await.expect("status");
        if let Some(result) = status.last_result {
            assert_eq!(result.outcome, UpdateOutcome::Applied);
            assert_eq!(result.to, NEXT);
            assert_eq!(status.phase, UpdatePhase::Idle);
            break;
        }
    }
    let stored = JsonStateFile::new(rig.data.path())
        .load()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.phase, RecordPhase::Confirmed);
}

#[tokio::test]
async fn confirming_without_an_update_does_nothing() {
    let rig = rig(good_release(&UpdateOptions::disabled().triple)).await;
    rig.composed
        .update
        .service
        .confirm()
        .await
        .expect("confirm");
    assert!(rig.composed.update.service.status().last_result.is_none());
}

#[test]
fn options_name_the_release_key_and_the_running_triple() {
    let options = options_for(None, std::path::PathBuf::from("kas"), 3);
    assert_eq!(options.version, CURRENT);
    assert_eq!(options.keys.len(), 2);
    assert_ne!(options.triple, "");
}
