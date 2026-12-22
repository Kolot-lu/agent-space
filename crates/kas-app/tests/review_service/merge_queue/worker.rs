//! Worker outcomes: send-back, block, FIFO and independent repos.

use super::super::{seed_agent, seed_coord, seed_worktree_worker, task_in_review};
use super::{
    add_web_repo, any_step, app_repo, approve, armed, branch_review, enable_checks, fail_script,
    ok_script, push_green, push_ready, queue_fx, queued_task, ready, task_status, wait_checking,
    wait_merged, wait_sent_back, wait_until,
};
use kas_app::testing::FakeProcessScript;
use kas_app::{AdvanceOutcome, CandidateOutcome};
use kas_domain::{AgentKind, AgentWorkspace, MergeStep, RepoCheckout, RepoId, TaskStatus};
use uuid::Uuid;

#[tokio::test]
async fn failed_check_sends_back_with_digest() {
    let fx = armed().await;
    push_ready(&fx, fail_script());
    let task = queued_task(&fx).await;
    approve(&fx, &task).await;
    wait_sent_back(&fx, task.id()).await;
    let listed = fx.queue.list(fx.review_fx.project).await.expect("list");
    assert!(
        listed
            .iter()
            .any(|entry| matches!(entry.step(), MergeStep::SentBack { .. }))
    );
    assert_eq!(task_status(&fx, &task).await, TaskStatus::InProgress);
}

#[tokio::test]
async fn conflict_sends_back() {
    let fx = armed().await;
    fx.review_fx
        .workspace
        .push_candidate_outcome(Ok(CandidateOutcome::Conflicts {
            files: vec!["a.rs".into()],
        }));
    let task = queued_task(&fx).await;
    approve(&fx, &task).await;
    wait_sent_back(&fx, task.id()).await;
}

#[tokio::test]
async fn target_moved_blocks_on_third_attempt() {
    let fx = armed().await;
    for _ in 0..3 {
        push_ready(&fx, ok_script());
        fx.review_fx
            .workspace
            .push_advance_outcome(Ok(AdvanceOutcome::TargetMoved));
    }
    let task = queued_task(&fx).await;
    approve(&fx, &task).await;
    wait_until(&fx, task.id(), |entries| {
        any_step(entries, |step| {
            matches!(
                step,
                MergeStep::Blocked {
                    reason: kas_domain::MergeFailure::TargetMoving
                }
            )
        })
    })
    .await;
}

#[tokio::test]
async fn repo_queue_is_fifo_and_repos_are_independent() {
    let fx = armed().await;
    let app = app_repo();
    push_ready(&fx, FakeProcessScript::hanging(11));
    let first = queued_task(&fx).await;
    approve(&fx, &first).await;
    wait_checking(&fx, first.id()).await;
    let worker = seed_agent(
        &fx.review_fx,
        "worker-b",
        AgentKind::Worker,
        Some(AgentWorkspace::Worktree {
            cwd: std::path::PathBuf::from("/wt-b"),
            repo: app,
            others: Vec::<RepoCheckout>::new(),
        }),
    )
    .await;
    fx.review_fx
        .workspace
        .push_branch_review(Ok(branch_review("kas/x/b")));
    let second = task_in_review(&fx.review_fx, Some(worker.id())).await;
    approve(&fx, &second).await;
    let listed = fx.queue.list(fx.review_fx.project).await.expect("list");
    let second_entry = listed
        .iter()
        .find(|e| e.task() == second.id())
        .expect("second");
    assert!(matches!(second_entry.step(), MergeStep::Queued));
    fx.queue
        .cancel_task(first.id())
        .await
        .expect("cancel first");
    push_green(&fx);
    wait_merged(&fx, second.id()).await;
}

#[tokio::test]
async fn two_repos_run_independently() {
    let fx = queue_fx().await;
    let app = app_repo();
    let web = RepoId::from_uuid(Uuid::from_u128(3));
    add_web_repo(&fx, web).await;
    enable_checks(&fx, app).await;
    enable_checks(&fx, web).await;
    let _coord = seed_coord(&fx.review_fx).await;
    let worker_a = seed_worktree_worker(&fx.review_fx).await;
    let worker_b = seed_agent(
        &fx.review_fx,
        "web-worker",
        AgentKind::Worker,
        Some(AgentWorkspace::Worktree {
            cwd: std::path::PathBuf::from("/wt-web"),
            repo: web,
            others: Vec::new(),
        }),
    )
    .await;
    fx.review_fx
        .workspace
        .push_branch_review(Ok(branch_review("kas/a")));
    let task_a = task_in_review(&fx.review_fx, Some(worker_a.id())).await;
    fx.review_fx
        .workspace
        .push_branch_review(Ok(branch_review("kas/b")));
    let task_b = task_in_review(&fx.review_fx, Some(worker_b.id())).await;
    fx.review_fx.workspace.push_candidate_outcome(Ok(ready()));
    fx.runner.push_script(FakeProcessScript::hanging(21));
    push_green(&fx);
    approve(&fx, &task_a).await;
    approve(&fx, &task_b).await;
    wait_merged(&fx, task_b.id()).await;
    let listed = fx.queue.list(fx.review_fx.project).await.expect("list");
    assert!(
        listed
            .iter()
            .any(|e| { e.task() == task_a.id() && matches!(e.step(), MergeStep::Checking { .. }) })
    );
    fx.queue.cancel_task(task_a.id()).await.expect("cancel");
}

#[tokio::test]
async fn failed_check_keeps_sent_back_and_cancels_sibling() {
    let fx = queue_fx().await;
    let app = app_repo();
    let web = RepoId::from_uuid(Uuid::from_u128(3));
    add_web_repo(&fx, web).await;
    enable_checks(&fx, app).await;
    enable_checks(&fx, web).await;
    let _coord = seed_coord(&fx.review_fx).await;
    let worker = seed_agent(
        &fx.review_fx,
        "multi",
        AgentKind::Worker,
        Some(AgentWorkspace::Worktree {
            cwd: std::path::PathBuf::from("/wt/app"),
            repo: app,
            others: vec![RepoCheckout {
                repo: web,
                path: std::path::PathBuf::from("/wt/web"),
            }],
        }),
    )
    .await;
    fx.review_fx
        .workspace
        .push_branch_review(Ok(branch_review("kas/app")));
    fx.review_fx
        .workspace
        .push_branch_review(Ok(branch_review("kas/web")));
    let task = task_in_review(&fx.review_fx, Some(worker.id())).await;
    fx.review_fx.workspace.push_candidate_outcome(Ok(ready()));
    fx.runner.push_script(fail_script());
    fx.review_fx.workspace.push_candidate_outcome(Ok(ready()));
    fx.runner.push_script(FakeProcessScript::hanging(41));
    approve(&fx, &task).await;
    wait_sent_back(&fx, task.id()).await;
    wait_until(&fx, task.id(), |entries| {
        entries.len() == 2
            && any_step(entries, |step| matches!(step, MergeStep::SentBack { .. }))
            && any_step(entries, |step| matches!(step, MergeStep::Cancelled))
    })
    .await;
    assert_eq!(task_status(&fx, &task).await, TaskStatus::InProgress);
}
