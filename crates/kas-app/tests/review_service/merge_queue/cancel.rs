//! Cancel, retry and resume behaviour of the merge queue.

use super::support::QueueFx;
use super::{
    all_step, app_repo, approve, armed, cargo_check, check_run_id, fill_heavy_cap, kill_run,
    ok_script, push_green, push_ready, queued_task, task_status, wait_blocked, wait_cancelled,
    wait_checking, wait_for, wait_merged,
};
use kas_app::testing::FakeProcessScript;
use kas_app::{AdvanceOutcome, MergeQueueRepo};
use kas_domain::{CommandStatus, MergeStep, NewMergeEntry, TaskStatus};
use uuid::Uuid;

#[tokio::test]
async fn target_dirty_blocks_and_retry_requeues() {
    let fx = armed().await;
    push_ready(&fx, ok_script());
    fx.review_fx
        .workspace
        .push_advance_outcome(Ok(AdvanceOutcome::TargetDirty {
            files: vec!["x".into()],
        }));
    let task = queued_task(&fx).await;
    approve(&fx, &task).await;
    wait_blocked(&fx, task.id()).await;
    let blocked = fx.queue.list(fx.review_fx.project).await.expect("list");
    push_green(&fx);
    fx.queue.retry(blocked[0].id()).await.expect("retry");
    wait_merged(&fx, task.id()).await;
}

#[tokio::test]
async fn send_back_cancels_queue_and_kills_check() {
    let fx = armed().await;
    push_ready(&fx, FakeProcessScript::hanging(4));
    let task = queued_task(&fx).await;
    approve(&fx, &task).await;
    wait_checking(&fx, task.id()).await;
    fx.review_fx
        .review
        .send_back(
            kas_app::ProjectScope::Owner,
            task.id(),
            "please fix tests".into(),
        )
        .await
        .expect("send_back");
    wait_cancelled(&fx, task.id()).await;
    assert_check_killed(&fx);
    assert_eq!(task_status(&fx, &task).await, TaskStatus::InProgress);
}

#[tokio::test]
async fn cancel_kills_running_check() {
    let fx = armed().await;
    push_ready(&fx, FakeProcessScript::hanging(3));
    let task = queued_task(&fx).await;
    approve(&fx, &task).await;
    wait_checking(&fx, task.id()).await;
    fx.queue.cancel_task(task.id()).await.expect("cancel");
    wait_cancelled(&fx, task.id()).await;
    assert_check_killed(&fx);
    assert_eq!(task_status(&fx, &task).await, TaskStatus::Review);
}

#[tokio::test]
async fn cancel_during_candidate_stays_cancelled() {
    let fx = armed().await;
    let _hold = fx.review_fx.workspace.hold_merge_candidate();
    push_green(&fx);
    let task = queued_task(&fx).await;
    approve(&fx, &task).await;
    wait_for(|| !fx.review_fx.workspace.merge_candidate_calls().is_empty()).await;
    fx.queue.cancel_task(task.id()).await.expect("cancel");
    fx.review_fx.workspace.release_merge_candidate();
    wait_cancelled(&fx, task.id()).await;
    assert_still_cancelled(&fx).await;
    assert_eq!(
        fx.review_fx.workspace.advance_target_calls(),
        Vec::<(std::path::PathBuf, String, String, String)>::new()
    );
    assert_eq!(task_status(&fx, &task).await, TaskStatus::Review);
}

#[tokio::test]
async fn cancel_during_advancing_stays_cancelled() {
    let fx = armed().await;
    let _hold = fx.review_fx.workspace.hold_advance_target();
    push_green(&fx);
    let task = queued_task(&fx).await;
    approve(&fx, &task).await;
    wait_for(|| !fx.review_fx.workspace.advance_target_calls().is_empty()).await;
    fx.queue.cancel_task(task.id()).await.expect("cancel");
    fx.review_fx.workspace.release_advance_target();
    wait_cancelled(&fx, task.id()).await;
    assert_still_cancelled(&fx).await;
    assert_eq!(task_status(&fx, &task).await, TaskStatus::Review);
}

#[tokio::test]
async fn cancel_cancels_queued_check() {
    let fx = armed().await;
    fx.queue
        .set_checks(fx.review_fx.project, app_repo(), vec![cargo_check()])
        .await
        .expect("cargo check");
    let (first, second) = fill_heavy_cap(&fx).await;
    fx.review_fx
        .workspace
        .push_candidate_outcome(Ok(super::ready()));
    fx.runner.push_script(FakeProcessScript::hanging(33));
    let task = queued_task(&fx).await;
    approve(&fx, &task).await;
    wait_checking(&fx, task.id()).await;
    let listed = fx.queue.list(fx.review_fx.project).await.expect("list");
    let run_id = check_run_id(&listed).expect("check run");
    wait_for(|| {
        matches!(
            fx.commands
                .get(kas_app::ProjectScope::Owner, run_id)
                .map(|run| run.status().clone()),
            Ok(CommandStatus::Queued { .. })
        )
    })
    .await;
    let spawned_before = fx.runner.spawned().len();
    fx.queue.cancel_task(task.id()).await.expect("cancel");
    wait_cancelled(&fx, task.id()).await;
    let finished = fx.commands.wait_finished(run_id).await.expect("wait");
    assert!(matches!(finished.status(), CommandStatus::Cancelled { .. }));
    assert_eq!(fx.runner.spawned().len(), spawned_before);
    assert_eq!(task_status(&fx, &task).await, TaskStatus::Review);
    kill_run(&fx, first.id()).await;
    kill_run(&fx, second.id()).await;
}

#[tokio::test]
async fn resume_requeues_running_steps() {
    let fx = armed().await;
    let task = queued_task(&fx).await;
    let mut entry = kas_domain::MergeEntry::new(NewMergeEntry {
        id: kas_domain::MergeEntryId::from_uuid(Uuid::from_u128(77)),
        project: fx.review_fx.project,
        task: task.id(),
        repo: app_repo(),
        repo_name: "app".into(),
        branch: "kas/x/worker".into(),
        target: "main".into(),
        now: time::OffsetDateTime::UNIX_EPOCH,
    })
    .expect("entry");
    entry
        .advance_to(MergeStep::Updating, time::OffsetDateTime::UNIX_EPOCH)
        .expect("updating");
    fx.entries.insert(&entry).await.expect("insert");
    push_green(&fx);
    fx.queue.resume().await.expect("resume");
    wait_merged(&fx, task.id()).await;
}

fn assert_check_killed(fx: &QueueFx) {
    assert!(fx.runner.spawned().iter().any(|p| p.was_killed()));
}

/// After a grace period the whole queue is still cancelled.
async fn assert_still_cancelled(fx: &QueueFx) {
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    let listed = fx.queue.list(fx.review_fx.project).await.expect("list");
    assert!(all_step(&listed, |step| matches!(
        step,
        MergeStep::Cancelled
    )));
}
