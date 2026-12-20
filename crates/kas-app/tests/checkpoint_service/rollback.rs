use super::*;
use kas_app::ProjectScope;

#[tokio::test]
async fn inplace_and_no_assignee_validation() {
    let fx = fixture().await;
    let inplace = seed_worker(&fx, "local", false).await;
    let task = new_task(&fx, "T").await;
    assert!(
        fx.checkpoints
            .create(ProjectScope::Owner, task.id(), "x".into())
            .await
            .is_err()
    );
    fx.tasks
        .assign(ProjectScope::Owner, task.id(), Some(inplace.id()))
        .await
        .unwrap();
    assert!(
        fx.checkpoints
            .create(ProjectScope::Owner, task.id(), "x".into())
            .await
            .is_err()
    );
    assert!(matches!(
        fx.checkpoints
            .list(ProjectScope::Owner, task.id())
            .await
            .unwrap()
            .target,
        CheckpointTarget::InPlace
    ));
}

#[tokio::test]
async fn rollback_refuses_done_and_backup_failure_skips_restore() {
    let fx = fixture().await;
    let worker = seed_worker(&fx, "worker", true).await;
    let done = finish(
        &fx,
        assign_start(&fx, new_task(&fx, "T").await, worker.id()).await,
    )
    .await;
    assert_eq!(*done.status(), TaskStatus::Done);
    fx.workspace.push_checkpoint_list(Ok(CheckpointList {
        items: vec![cp(1, "old", 1)],
        current: Some(1),
    }));
    assert!(matches!(
        fx.checkpoints
            .rollback(ProjectScope::Owner, done.id(), 1)
            .await,
        Err(AppError::Validation(_))
    ));
    let open = assign_start(&fx, new_task(&fx, "Open").await, worker.id()).await;
    fx.workspace.push_checkpoint_list(Ok(CheckpointList {
        items: vec![cp(1, "keep", 1)],
        current: None,
    }));
    fx.workspace
        .push_checkpoint(Err(AppError::Runtime("backup failed".into())));
    assert!(
        fx.checkpoints
            .rollback(ProjectScope::Owner, open.id(), 1)
            .await
            .is_err()
    );
    assert_eq!(fx.workspace.restore_checkpoint_calls().len(), 0);
}

#[tokio::test]
async fn rollback_takes_backup_and_notes() {
    let fx = fixture().await;
    let worker = seed_worker(&fx, "worker", true).await;
    let task = assign_start(&fx, new_task(&fx, "Feature").await, worker.id()).await;
    let _ = fx.workspace.create_checkpoint_calls();
    fx.workspace.push_checkpoint_list(Ok(CheckpointList {
        items: vec![cp(1, "before", 1)],
        current: None,
    }));
    fx.workspace
        .push_checkpoint(Ok(cp(2, "Backup before rolling back to “before”", 2)));
    fx.workspace.push_restore(Ok(()));
    let outcome = fx
        .checkpoints
        .rollback(ProjectScope::Owner, task.id(), 1)
        .await
        .unwrap();
    assert_eq!(outcome.backup.number, 2);
    assert_eq!(fx.workspace.restore_checkpoint_calls().len(), 1);
    let notes = fx.mailbox.list_by_project(fx.project, 20).await.unwrap();
    assert!(notes.iter().any(|m| m.body().contains("rolled back")));
}
