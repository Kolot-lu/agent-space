//! Wait helpers for merge-queue tests.

use super::QueueFx;
use kas_domain::MergeStep;
use std::time::Duration;

pub(super) async fn wait_until(
    fx: &QueueFx,
    task: kas_domain::TaskId,
    pred: impl Fn(&[kas_domain::MergeEntry]) -> bool,
) {
    let start = std::time::Instant::now();
    loop {
        let entries = fx.queue.list(fx.review_fx.project).await.expect("list");
        let mine: Vec<_> = entries.into_iter().filter(|e| e.task() == task).collect();
        if pred(&mine) {
            return;
        }
        assert!(
            start.elapsed() <= Duration::from_secs(3),
            "timeout waiting for queue: {mine:?}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

pub(super) fn any_step(
    entries: &[kas_domain::MergeEntry],
    pred: impl Fn(&MergeStep) -> bool,
) -> bool {
    entries.iter().any(|e| pred(e.step()))
}

pub(super) fn all_step(
    entries: &[kas_domain::MergeEntry],
    pred: impl Fn(&MergeStep) -> bool,
) -> bool {
    entries.iter().all(|e| pred(e.step()))
}

pub(super) async fn wait_merged(fx: &QueueFx, task: kas_domain::TaskId) {
    wait_until(fx, task, |entries| {
        all_step(entries, |step| matches!(step, MergeStep::Merged { .. }))
    })
    .await;
}

pub(super) async fn wait_sent_back(fx: &QueueFx, task: kas_domain::TaskId) {
    wait_until(fx, task, |entries| {
        any_step(entries, |step| matches!(step, MergeStep::SentBack { .. }))
    })
    .await;
}

pub(super) async fn wait_blocked(fx: &QueueFx, task: kas_domain::TaskId) {
    wait_until(fx, task, |entries| {
        any_step(entries, |step| matches!(step, MergeStep::Blocked { .. }))
    })
    .await;
}

pub(super) async fn wait_checking(fx: &QueueFx, task: kas_domain::TaskId) {
    wait_until(fx, task, |entries| {
        any_step(entries, |step| matches!(step, MergeStep::Checking { .. }))
    })
    .await;
}

pub(super) async fn wait_cancelled(fx: &QueueFx, task: kas_domain::TaskId) {
    wait_until(fx, task, |entries| {
        all_step(entries, |step| matches!(step, MergeStep::Cancelled))
    })
    .await;
}

pub(super) async fn wait_for(pred: impl Fn() -> bool) {
    let start = std::time::Instant::now();
    loop {
        if pred() {
            return;
        }
        assert!(
            start.elapsed() <= Duration::from_secs(3),
            "timeout waiting for fake"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}
