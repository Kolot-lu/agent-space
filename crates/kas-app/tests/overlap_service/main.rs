//! [`OverlapService`] tests on fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod batch;
mod repos;
mod support;

use kas_app::{AppEvent, ProjectScope};
use kas_domain::{RoleName, TaskCommand, TaskTitle};
use std::path::PathBuf;
use support::{
    fixture, inplace_pair, live_pair, notes, seed_inplace, seed_worker, set_live, spec_with,
    started_task,
};

#[tokio::test]
async fn declared_paths_overlap() {
    let fx = fixture().await;
    inplace_pair(&fx, "crates/shared.rs").await;
    let overlaps = fx.service.overlaps(fx.project).await.expect("overlaps");
    assert_eq!(overlaps.len(), 1);
    assert_eq!(overlaps[0].paths, vec!["crates/shared.rs".to_owned()]);
}

#[tokio::test]
async fn live_diff_overlap() {
    let fx = fixture().await;
    live_pair(&fx, &["live.rs"]).await;
    let overlaps = fx.service.overlaps(fx.project).await.expect("overlaps");
    assert_eq!(overlaps.len(), 1);
    assert_eq!(overlaps[0].paths, vec!["live.rs".to_owned()]);
}

#[tokio::test]
async fn note_not_repeated_for_same_pair() {
    let fx = fixture().await;
    inplace_pair(&fx, "same.rs").await;
    fx.service.check(fx.project).await.expect("check");
    fx.service.check(fx.project).await.expect("check again");
    let recorded = notes(&fx);
    assert_eq!(recorded.len(), 1);
    assert!(recorded[0].contains("Tasks “Alpha” and “Beta” both touch: same.rs"));
    assert!(recorded[0].contains("Consider ordering them or merging the work."));
}

#[tokio::test]
async fn new_path_sends_another_note() {
    let fx = fixture().await;
    live_pair(&fx, &["one.rs"]).await;
    fx.service.check(fx.project).await.expect("check");
    set_live(&fx, "/wt-a", &["one.rs", "two.rs"]);
    set_live(&fx, "/wt-b", &["one.rs", "two.rs"]);
    fx.service.check(fx.project).await.expect("check grown");
    assert_eq!(notes(&fx).len(), 2);
}

#[tokio::test]
async fn git_error_skips_that_task() {
    let fx = fixture().await;
    live_pair(&fx, &["keep.rs"]).await;
    let skipped = seed_worker(&fx, "cam", "/wt-c").await;
    fx.workspace.fail_changed_paths(PathBuf::from("/wt-c"));
    started_task(&fx, "Gamma", &["keep.rs"], skipped.id()).await;
    let overlaps = fx.service.overlaps(fx.project).await.expect("overlaps");
    assert_eq!(overlaps.len(), 1);
    assert_eq!(overlaps[0].paths, vec!["keep.rs".to_owned()]);
}

#[tokio::test]
async fn todo_and_done_tasks_are_ignored() {
    let fx = fixture().await;
    let active = seed_inplace(&fx, "ann").await;
    let queued = seed_inplace(&fx, "bob").await;
    let finished = seed_inplace(&fx, "cam").await;
    started_task(&fx, "Alpha", &["x.rs"], active.id()).await;
    let todo = fx
        .tasks
        .create(
            fx.project,
            TaskTitle::new("Todo").expect("title"),
            spec_with(&["x.rs"]),
            RoleName::new("core").expect("role"),
        )
        .await
        .expect("todo");
    fx.tasks
        .assign(ProjectScope::Owner, todo.id(), Some(queued.id()))
        .await
        .expect("assign");
    let done = started_task(&fx, "Done", &["x.rs"], finished.id()).await;
    fx.tasks
        .apply(ProjectScope::Owner, done.id(), TaskCommand::SubmitForReview)
        .await
        .expect("review");
    fx.tasks
        .apply(ProjectScope::Owner, done.id(), TaskCommand::Approve)
        .await
        .expect("approve");
    let overlaps = fx.service.overlaps(fx.project).await.expect("overlaps");
    assert_eq!(overlaps, Vec::new());
}

#[tokio::test]
async fn check_publishes_when_set_changes() {
    let fx = fixture().await;
    inplace_pair(&fx, "same.rs").await;
    let mut stream = fx.deps.bus.subscribe();
    fx.service.check(fx.project).await.expect("check");
    let event = stream.next().await;
    assert!(matches!(
        event,
        Some(AppEvent::OverlapsChanged { project }) if project == fx.project
    ));
}
