//! Approve merges what a task handed in, not whatever its agent's branch holds by then, in
//! the order the tasks were first handed in.

#![allow(clippy::panic)]

use super::*;
use kas_app::testing::FixedClock;
use kas_domain::Task;

/// [`fixture`] with a clock the test can move, so hand-ins have an order.
pub(super) async fn timed() -> (Fixture, Arc<FixedClock>, Agent) {
    let mut fx = fixture().await;
    let clock = Arc::new(FixedClock::new(OffsetDateTime::UNIX_EPOCH));
    fx.deps.clock = Arc::clone(&clock) as Arc<dyn kas_app::Clock>;
    fx.tasks = TaskService::new(fx.deps.clone());
    fx.review = ReviewService::new(fx.deps.clone(), Arc::clone(&fx.mailbox));
    let _ = seed_coord(&fx).await;
    let agent = seed_worktree_worker(&fx).await;
    (fx, clock, agent)
}

pub(super) async fn hand_in(fx: &Fixture, clock: &FixedClock, title: &str, agent: &Agent) -> Task {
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

pub(super) async fn reload(fx: &Fixture, task: &Task) -> Task {
    fx.tasks
        .get(ProjectScope::Owner, task.id())
        .await
        .expect("task")
}

pub(super) fn point(task: &Task) -> String {
    task.hand_ins().first().expect("hand-in").commit.clone()
}

pub(super) async fn approve(fx: &Fixture, task: &Task) -> AppResult<ApproveOutcome> {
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

#[tokio::test]
async fn a_branch_that_moved_after_the_hand_in_is_refused_until_handed_in_again() {
    let (fx, clock, agent) = timed().await;
    let task = hand_in(&fx, &clock, "A", &agent).await;
    fx.workspace.move_branch(&point(&task), "f00dbeefcafe");

    match approve(&fx, &task).await {
        Err(AppError::Validation(message)) => {
            assert!(message.contains("moved after the hand-in"), "{message}");
            assert!(message.contains("now at f00dbee."), "{message}");
            assert!(message.contains("handed- was handed in"), "{message}");
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
    assert_eq!(fx.workspace.used_hand_ins(), Vec::<String>::new());

    fx.tasks
        .complete(ProjectScope::Owner, task.id(), "again".into())
        .await
        .expect("complete again");
    let task = reload(&fx, &task).await;
    approve_merging(&fx, &task).await;
    assert_eq!(fx.workspace.used_hand_ins(), [point(&task)]);
}

#[tokio::test]
async fn work_on_the_next_task_does_not_hold_back_the_reviewed_one() {
    let (fx, clock, agent) = timed().await;
    let first = hand_in(&fx, &clock, "A", &agent).await;
    let second = kas_app::testing::create_titled_task(&fx.tasks, fx.project, "B").await;
    fx.tasks
        .assign(ProjectScope::Owner, second.id(), Some(agent.id()))
        .await
        .expect("assign");
    clock.advance(std::time::Duration::from_secs(60));
    command(&fx, &second, TaskCommand::Start).await;
    fx.workspace.move_branch(&point(&first), "f00dbeefcafe");

    fx.workspace.push_merge_outcome(Ok(MergeOutcome::Merged {
        commit: "merge".into(),
    }));
    let notes = notes(approve(&fx, &first).await.expect("approve"));
    assert_eq!(notes, ["later commits of kas/fake/agent stay out"]);
    assert_eq!(fx.workspace.used_hand_ins(), [point(&first)]);
}

pub(super) fn notes(outcome: ApproveOutcome) -> Vec<String> {
    let ApproveOutcome::Done { merges } = outcome else {
        panic!("expected done, got {outcome:?}");
    };
    merges.into_iter().filter_map(|merge| merge.note).collect()
}

#[tokio::test]
async fn work_the_target_already_has_closes_the_task_and_says_so() {
    let (fx, clock, agent) = timed().await;
    let task = hand_in(&fx, &clock, "A", &agent).await;

    let notes = notes(approve(&fx, &task).await.expect("approve"));
    assert_eq!(notes, ["already in main"]);
    assert_eq!(*reload(&fx, &task).await.status(), TaskStatus::Done);
}

#[tokio::test]
async fn a_lookalike_in_the_target_stops_approve_until_closed_without_a_merge() {
    let (fx, clock, agent) = timed().await;
    let task = hand_in(&fx, &clock, "A", &agent).await;
    fx.workspace.add_lookalike(&point(&task), "c0ffeec0ffee");

    match approve(&fx, &task).await {
        Err(AppError::Validation(message)) => {
            assert!(message.contains("handed- and c0ffeec"), "{message}");
            assert!(message.contains("close_without_merge"), "{message}");
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
    assert_eq!(*reload(&fx, &task).await.status(), TaskStatus::Review);
    assert_eq!(fx.workspace.used_hand_ins(), Vec::<String>::new());

    assert_eq!(
        close(&fx, &task).await,
        "closed without a merge, 2 commit(s) of kas/fake/agent stay out of main"
    );
    assert_eq!(fx.workspace.used_hand_ins(), Vec::<String>::new());
}

#[tokio::test]
async fn closing_work_that_reached_the_target_under_other_hashes_says_all_of_it_is_there() {
    let (fx, clock, agent) = timed().await;
    let task = hand_in(&fx, &clock, "A", &agent).await;
    fx.workspace.add_lookalike(&point(&task), "c0ffeec0ffee");
    // The branch is two commits ahead by hash, but every commit has a patch twin in main.
    fx.workspace.set_missing_commits(&point(&task), &[]);

    assert_eq!(
        close(&fx, &task).await,
        "closed without a merge: all of its work is already in main"
    );
}

/// Closes the task with its branch two commits ahead of main by hash; says what was noted.
async fn close(fx: &Fixture, task: &Task) -> String {
    fx.workspace.push_branch_review(Ok(ahead(2)));
    let closed = fx
        .review
        .close_without_merge(ProjectScope::Owner, task.id())
        .await
        .expect("close");
    assert_eq!(*reload(fx, task).await.status(), TaskStatus::Done);
    closed[0].note.clone().expect("note")
}

/// A review of the agent's branch that is `commits` ahead of main and has nothing else.
fn ahead(commits: u32) -> BranchReview {
    BranchReview {
        branch: "kas/fake/agent".into(),
        target: "main".into(),
        commits_ahead: commits,
        files: Vec::new(),
        uncommitted_files: 0,
        conflicts: Vec::new(),
    }
}
