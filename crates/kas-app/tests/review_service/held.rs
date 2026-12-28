//! Approve of a hand-in whose own work the target already holds: nothing is merged, whatever
//! else the agent's branch carries.

use super::hand_in::{approve, hand_in, notes, point, reload, timed};
use super::*;
use kas_app::HeldRule;

#[tokio::test]
async fn picked_work_on_top_of_unreviewed_commits_is_approved_without_its_turn() {
    let (fx, clock, agent) = timed().await;
    let below = hand_in(&fx, &clock, "edit", &agent).await;
    let task = hand_in(&fx, &clock, "storage", &agent).await;
    fx.workspace.stack_on(&point(&below), &point(&task));
    fx.workspace.hold_in_target(&point(&task), HeldRule::Twins);
    fx.workspace.set_missing_commits(
        &point(&task),
        &[("1111111aaaa", "edit"), ("2222222bbbb", "cancel")],
    );

    let notes = notes(approve(&fx, &task).await.expect("approve"));
    assert_eq!(
        notes,
        ["already in main; not in main: 1111111 edit, 2222222 cancel"]
    );
    assert_eq!(*reload(&fx, &task).await.status(), TaskStatus::Done);
    assert_eq!(fx.workspace.used_hand_ins(), Vec::<String>::new());
    // Only the commits above the earlier hand-in count as this task's own.
    assert_eq!(
        fx.workspace.asked_base(&point(&task)),
        Some(Some(point(&below)))
    );
    assert_eq!(*reload(&fx, &below).await.status(), TaskStatus::Review);
}

#[tokio::test]
async fn work_rebased_after_the_hand_in_is_approved_although_it_looks_different() {
    let (fx, clock, agent) = timed().await;
    let task = hand_in(&fx, &clock, "A", &agent).await;
    fx.workspace.add_lookalike(&point(&task), "c0ffeec0ffee");
    fx.workspace
        .hold_in_target(&point(&task), HeldRule::Content);

    let notes = notes(approve(&fx, &task).await.expect("approve"));
    assert_eq!(
        notes,
        ["already in main: main holds all of it, plus later changes"]
    );
    assert_eq!(fx.workspace.asked_base(&point(&task)), Some(None));
}

#[tokio::test]
async fn a_branch_that_moved_on_does_not_stop_approving_held_work() {
    let (fx, clock, agent) = timed().await;
    let task = hand_in(&fx, &clock, "A", &agent).await;
    fx.workspace.move_branch(&point(&task), "f00dbeefcafe");
    fx.workspace.hold_in_target(&point(&task), HeldRule::Twins);

    let notes = notes(approve(&fx, &task).await.expect("approve"));
    assert_eq!(notes, ["already in main"]);
    assert_eq!(*reload(&fx, &task).await.status(), TaskStatus::Done);
}

#[tokio::test]
async fn closing_held_work_counts_only_what_the_target_lacks() {
    let (fx, clock, agent) = timed().await;
    let task = hand_in(&fx, &clock, "A", &agent).await;
    fx.workspace.hold_in_target(&point(&task), HeldRule::Twins);
    let own = point(&task);
    fx.workspace
        .set_missing_commits(&own, &[(&own, "own"), ("1111111aaaa", "next")]);

    let closed = fx
        .review
        .close_without_merge(ProjectScope::Owner, task.id())
        .await
        .expect("close");
    assert_eq!(
        closed[0].note.as_deref(),
        Some("closed without a merge, 1 commit(s) of kas/fake/agent stay out of main")
    );
}
