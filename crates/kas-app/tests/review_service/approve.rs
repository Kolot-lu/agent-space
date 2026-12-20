use super::*;
use kas_app::ProjectScope;
use std::path::PathBuf;

#[tokio::test]
async fn approve_inplace_marks_done() {
    let fx = fixture().await;
    let _coord = seed_coord(&fx).await;
    let worker = seed_agent(
        &fx,
        "worker",
        AgentKind::Worker,
        Some(AgentWorkspace::InPlace {
            cwd: PathBuf::from("/project"),
        }),
    )
    .await;
    let task = task_in_review(&fx, Some(worker.id())).await;
    assert_approve_done(&fx.review, &fx, task.id(), None).await;
}

#[tokio::test]
async fn approve_worktree_merge_done() {
    let fx = fixture().await;
    let commit = "abcdef0123456789";
    let task = review_task_with_merge(&fx, commit).await;
    assert_approve_done(&fx.review, &fx, task.id(), Some(commit)).await;
}

#[tokio::test]
async fn approve_succeeds_when_mailbox_note_fails() {
    let fx = fixture().await;
    let commit = "deadbeef01234567";
    let task = review_task_with_merge(&fx, commit).await;
    let review = review_with_failing_mailbox(fx.deps.clone());
    assert_approve_done(&review, &fx, task.id(), Some(commit)).await;
}

#[tokio::test]
async fn approve_conflicts_keeps_review() {
    let fx = fixture().await;
    let worker = seed_worktree_worker(&fx).await;
    script_worktree(
        &fx,
        vec!["a.rs".into()],
        MergeOutcome::Conflicts {
            files: vec!["a.rs".into()],
        },
    );
    let task = task_in_review(&fx, Some(worker.id())).await;
    assert!(matches!(
        fx.review
            .approve(ProjectScope::Owner, task.id())
            .await
            .unwrap(),
        ApproveOutcome::Conflicts { .. }
    ));
    assert_eq!(
        *fx.tasks
            .get(ProjectScope::Owner, task.id())
            .await
            .unwrap()
            .status(),
        TaskStatus::Review
    );
}

#[tokio::test]
async fn approve_wrong_status_is_validation() {
    let fx = fixture().await;
    let task = fx
        .tasks
        .create(
            fx.project,
            TaskTitle::new("Todo").expect("title"),
            TaskSpec::default(),
            RoleName::new("core").expect("role"),
        )
        .await
        .expect("create");
    let err = fx
        .review
        .approve(ProjectScope::Owner, task.id())
        .await
        .expect_err("todo");
    assert!(matches!(err, AppError::Validation(_)));
}
