//! Approve merges what a task handed in, not whatever its agent's branch holds by then, in
//! the order the tasks were first handed in.

#![allow(clippy::panic)]

use super::*;
use kas_app::testing::FixedClock;
use kas_domain::Task;

/// [`fixture`] with a clock the test can move, so hand-ins have an order.
async fn timed() -> (Fixture, Arc<FixedClock>, Agent) {
    let mut fx = fixture().await;
    let clock = Arc::new(FixedClock::new(OffsetDateTime::UNIX_EPOCH));
    fx.deps.clock = Arc::clone(&clock) as Arc<dyn kas_app::Clock>;
    fx.tasks = TaskService::new(fx.deps.clone());
    fx.review = ReviewService::new(fx.deps.clone(), Arc::clone(&fx.mailbox));
    let _ = seed_coord(&fx).await;
    let agent = seed_worktree_worker(&fx).await;
    (fx, clock, agent)
}

async fn hand_in(fx: &Fixture, clock: &FixedClock, title: &str, agent: &Agent) -> Task {
    clock.advance(std::time::Duration::from_secs(60));
    task_in_review_titled(fx, title, Some(agent.id())).await
}

async fn hand_in_again(fx: &Fixture, clock: &FixedClock, task: &Task) -> Task {
    clock.advance(std::time::Duration::from_secs(60));
    command(fx, task, TaskCommand::SubmitForReview).await;
    reload(fx, task).await
}

async fn send_back(fx: &Fixture, task: &Task) {
    fx.review
        .send_back(ProjectScope::Owner, task.id(), "fix it".into())
        .await
        .expect("send back");
}

async fn reload(fx: &Fixture, task: &Task) -> Task {
    fx.tasks
        .get(ProjectScope::Owner, task.id())
        .await
        .expect("task")
}

fn point(task: &Task) -> String {
    task.hand_ins().first().expect("hand-in").commit.clone()
}

async fn approve(fx: &Fixture, task: &Task) -> AppResult<ApproveOutcome> {
    fx.review.approve(ProjectScope::Owner, task.id()).await
}

async fn approve_merging(fx: &Fixture, task: &Task) {
    fx.workspace.push_merge_outcome(Ok(MergeOutcome::Merged {
        commit: "merge".into(),
    }));
    approve(fx, task).await.expect("approve");
}

async fn assert_waits_for(fx: &Fixture, task: &Task, title: &str) {
    match approve(fx, task).await {
        Err(AppError::Validation(message)) => {
            assert!(message.contains(&format!("\"{title}\"")), "{message}");
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
}

async fn may_include(fx: &Fixture, task: &Task) -> Vec<String> {
    fx.review
        .get(ProjectScope::Owner, task.id())
        .await
        .expect("review")
        .may_include
}

async fn command(fx: &Fixture, task: &Task, command: TaskCommand) {
    fx.tasks
        .apply(ProjectScope::Owner, task.id(), command)
        .await
        .expect("command");
}

#[tokio::test]
async fn approve_merges_the_handed_in_commit_and_later_work_waits() {
    let (fx, clock, agent) = timed().await;
    let first = hand_in(&fx, &clock, "A", &agent).await;
    let second = hand_in(&fx, &clock, "B", &agent).await;

    assert_waits_for(&fx, &second, "A").await;
    assert_eq!(fx.workspace.used_hand_ins(), Vec::<String>::new());
    assert_eq!(may_include(&fx, &first).await, Vec::<String>::new());

    approve_merging(&fx, &first).await;
    approve_merging(&fx, &second).await;
    assert_eq!(
        fx.workspace.used_hand_ins(),
        [point(&first), point(&second)]
    );
}

#[tokio::test]
async fn a_sent_back_task_still_goes_first_after_the_next_was_handed_in() {
    let (fx, clock, agent) = timed().await;
    let first = hand_in(&fx, &clock, "A", &agent).await;
    send_back(&fx, &first).await;
    let second = hand_in(&fx, &clock, "B", &agent).await;
    assert_waits_for(&fx, &second, "A").await;

    let first = hand_in_again(&fx, &clock, &first).await;
    assert_eq!(may_include(&fx, &first).await, ["B"]);
    assert_waits_for(&fx, &second, "A").await;
    approve_merging(&fx, &first).await;
    approve_merging(&fx, &second).await;
}

#[tokio::test]
async fn two_sent_back_tasks_do_not_hold_each_other_forever() {
    let (fx, clock, agent) = timed().await;
    let first = hand_in(&fx, &clock, "A", &agent).await;
    send_back(&fx, &first).await;
    let second = hand_in(&fx, &clock, "B", &agent).await;
    send_back(&fx, &second).await;

    let first = hand_in_again(&fx, &clock, &first).await;
    assert_waits_for(&fx, &first, "B").await;
    let second = hand_in_again(&fx, &clock, &second).await;
    approve_merging(&fx, &first).await;
    approve_merging(&fx, &second).await;
}

#[tokio::test]
async fn completing_a_reviewed_task_keeps_its_point_once_the_agent_moved_on() {
    let (fx, clock, agent) = timed().await;
    let first = hand_in(&fx, &clock, "A", &agent).await;
    let second = kas_app::testing::create_titled_task(&fx.tasks, fx.project, "B").await;
    fx.tasks
        .assign(ProjectScope::Owner, second.id(), Some(agent.id()))
        .await
        .expect("assign");
    command(&fx, &second, TaskCommand::Start).await;

    let kept = fx
        .tasks
        .complete(ProjectScope::Owner, first.id(), "more".into())
        .await
        .expect("complete");
    assert_eq!(point(&kept), point(&first));
}

#[tokio::test]
async fn the_commit_is_held_by_a_ref_until_approve() {
    let (fx, clock, agent) = timed().await;
    let task = hand_in(&fx, &clock, "A", &agent).await;
    assert_eq!(fx.workspace.kept_commits(), [point(&task)]);
    approve_merging(&fx, &task).await;
    assert_eq!(fx.workspace.kept_commits(), Vec::<String>::new());
}

#[tokio::test]
async fn a_missing_commit_is_refused() {
    let (fx, clock, agent) = timed().await;
    let task = hand_in(&fx, &clock, "A", &agent).await;
    fx.workspace.lose_commit(&point(&task));
    match approve(&fx, &task).await {
        Err(AppError::Validation(message)) => {
            assert!(message.contains("hand the task in again"), "{message}");
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[tokio::test]
async fn a_task_stored_without_a_point_merges_the_branch() {
    let (fx, clock, agent) = timed().await;
    let mut task = hand_in(&fx, &clock, "A", &agent).await;
    task.set_hand_ins(Vec::new());
    fx.deps.tasks.save(&task).await.expect("save");
    approve_merging(&fx, &task).await;
    assert_eq!(fx.workspace.used_hand_ins(), Vec::<String>::new());
}
