//! Approve and enqueue behaviour of the merge queue.

use super::{
    app_repo, approve, armed, check, ok_script, project_root, push_green, push_ready, queue_fx,
    queued_task, run_detached, task_status, wait_blocked, wait_merged,
};
use kas_app::testing::FakeProcessScript;
use kas_app::{AdvanceOutcome, ApproveOutcome, ProjectScope};
use kas_domain::{CommandStatus, TaskStatus};
use uuid::Uuid;

#[tokio::test]
async fn approve_without_checks_still_merges() {
    let fx = queue_fx().await;
    let task = super::super::review_task_with_merge(&fx.review_fx, "abc1234").await;
    assert!(matches!(
        approve(&fx, &task).await,
        ApproveOutcome::Done { .. }
    ));
}

#[tokio::test]
async fn approve_with_checks_queues() {
    let fx = armed().await;
    push_green(&fx);
    let task = queued_task(&fx).await;
    let outcome = approve(&fx, &task).await;
    assert!(
        matches!(
            &outcome,
            ApproveOutcome::Queued { repos } if repos.len() == 1 && repos[0].position == 1
        ),
        "expected queued, got {outcome:?}"
    );
    assert_eq!(task_status(&fx, &task).await, TaskStatus::Review);
    wait_merged(&fx, task.id()).await;
    assert_eq!(task_status(&fx, &task).await, TaskStatus::Done);
}

#[tokio::test]
async fn already_queued_is_validation() {
    let fx = armed().await;
    push_ready(&fx, FakeProcessScript::hanging(7));
    let task = queued_task(&fx).await;
    approve(&fx, &task).await;
    let err = fx
        .review_fx
        .review
        .approve(ProjectScope::Owner, task.id())
        .await
        .expect_err("second");
    assert!(matches!(err, kas_app::AppError::Validation(msg) if msg == "already queued for merge"));
    fx.queue.cancel_task(task.id()).await.expect("cancel");
}

#[tokio::test]
async fn set_checks_validation() {
    let fx = queue_fx().await;
    let dup = check();
    let err = fx
        .queue
        .set_checks(fx.review_fx.project, app_repo(), vec![dup.clone(), dup])
        .await
        .expect_err("dup");
    assert!(matches!(err, kas_app::AppError::Domain(_)));
}

#[tokio::test]
async fn wait_finished_and_digest_cover_exit_fail_and_kill() {
    let fx = queue_fx().await;
    let cwd = project_root(&fx).await;
    let run = run_detached(&fx, vec!["true".into()], cwd.clone(), ok_script()).await;
    let finished = fx.commands.wait_finished(run.id()).await.expect("wait");
    assert!(matches!(
        finished.status(),
        CommandStatus::Exited { code: 0 }
    ));
    assert!(fx.commands.digest(run.id()).is_some());

    let failed = run_detached(&fx, vec!["false".into()], cwd.clone(), super::fail_script()).await;
    let finished = fx
        .commands
        .wait_finished(failed.id())
        .await
        .expect("wait fail");
    assert!(matches!(
        finished.status(),
        CommandStatus::Exited { code: 1 }
    ));

    let hanging = run_detached(
        &fx,
        vec!["sleep".into()],
        cwd,
        FakeProcessScript::hanging(5),
    )
    .await;
    fx.commands
        .kill(
            ProjectScope::Owner,
            hanging.id(),
            kas_domain::Killer::User,
            "stop".into(),
        )
        .await
        .expect("kill");
    let finished = fx
        .commands
        .wait_finished(hanging.id())
        .await
        .expect("wait kill");
    assert!(matches!(finished.status(), CommandStatus::Killed { .. }));
    let missing = fx
        .commands
        .wait_finished(kas_domain::CommandId::from_uuid(Uuid::from_u128(999)))
        .await
        .expect_err("missing");
    assert!(matches!(missing, kas_app::AppError::NotFound { .. }));
}

#[tokio::test]
async fn the_queue_builds_its_candidate_from_the_handed_in_commit() {
    let fx = armed().await;
    push_green(&fx);
    let task = queued_task(&fx).await;
    approve(&fx, &task).await;
    wait_merged(&fx, task.id()).await;
    let point = task.hand_ins()[0].commit.clone();
    assert_eq!(fx.review_fx.workspace.used_hand_ins(), [point]);
}

#[tokio::test]
async fn the_queue_blocks_a_branch_that_moved_while_it_waited() {
    let fx = armed().await;
    push_ready(&fx, ok_script());
    fx.review_fx
        .workspace
        .push_advance_outcome(Ok(AdvanceOutcome::TargetDirty {
            files: vec!["dirty.txt".into()],
        }));
    let task = queued_task(&fx).await;
    approve(&fx, &task).await;
    wait_blocked(&fx, task.id()).await;
    let point = task.hand_ins()[0].commit.clone();
    fx.review_fx.workspace.move_branch(&point, "f00dbeefcafe");

    let entries = fx.queue.list(fx.review_fx.project).await.expect("list");
    fx.queue.retry(entries[0].id()).await.expect("retry");
    wait_blocked(&fx, task.id()).await;

    let entries = fx.queue.list(fx.review_fx.project).await.expect("list");
    let step = format!("{:?}", entries[0].step());
    assert!(step.contains("moved after the hand-in"), "{step}");
    assert_eq!(fx.review_fx.workspace.used_hand_ins(), [point]);
    assert_eq!(task_status(&fx, &task).await, TaskStatus::Review);
}
