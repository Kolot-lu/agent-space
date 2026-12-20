//! Scope, truncation, title clipping and missing-task cases.

use super::support::{apply_owner, assign_owner, fixture, new_task, seed_worker};
use kas_app::testing::write_bare_git_dir;
use kas_app::{AppError, Clock, NewProject, ProjectService};
use kas_domain::{AgentEventKind, ProjectIcon, ProjectName, TaskCommand};

#[tokio::test]
async fn assignee_from_another_project_is_rejected() {
    let fx = fixture().await;
    let other_root = tempfile::tempdir().unwrap();
    write_bare_git_dir(other_root.path(), "main");
    let other = ProjectService::new(fx.deps.clone())
        .create(NewProject {
            name: ProjectName::new("other").unwrap(),
            root: other_root.path().to_path_buf(),
            description: None,
            icon: ProjectIcon::Monogram,
        })
        .await
        .unwrap();
    let foreign = seed_worker(&fx, other.id(), "foreign").await;
    let task = new_task(&fx, "Scoped").await;
    let mut stored = fx.deps.tasks.get(task.id()).await.unwrap().unwrap();
    stored.assign(Some(foreign.id()));
    fx.deps.tasks.save(&stored).await.unwrap();
    apply_owner(&fx, task.id(), TaskCommand::Start).await;
    let err = fx.timeline.task_timeline(task.id()).await.unwrap_err();
    assert!(matches!(err, AppError::Validation(_)));
}

#[tokio::test]
async fn more_than_five_thousand_entries_are_truncated() {
    let fx = fixture().await;
    let worker = seed_worker(&fx, fx.project, "worker").await;
    let task = new_task(&fx, "Many").await;
    assign_owner(&fx, task.id(), worker.id()).await;
    apply_owner(&fx, task.id(), TaskCommand::Start).await;
    for i in 0..5001 {
        fx.deps
            .event_log
            .append(
                worker.id(),
                fx.clock.now(),
                AgentEventKind::UserMessage {
                    text: format!("prompt {i}"),
                    attachments: Vec::new(),
                },
            )
            .await
            .unwrap();
    }
    let timeline = fx.timeline.task_timeline(task.id()).await.unwrap();
    assert!(timeline.truncated);
    assert_eq!(timeline.entries.len(), 5000);
}

#[tokio::test]
async fn long_title_is_trimmed_with_ellipsis() {
    let fx = fixture().await;
    let worker = seed_worker(&fx, fx.project, "worker").await;
    let task = new_task(&fx, "Title").await;
    assign_owner(&fx, task.id(), worker.id()).await;
    apply_owner(&fx, task.id(), TaskCommand::Start).await;
    let prompt = "x".repeat(140);
    fx.deps
        .event_log
        .append(
            worker.id(),
            fx.clock.now(),
            AgentEventKind::UserMessage {
                text: prompt,
                attachments: Vec::new(),
            },
        )
        .await
        .unwrap();
    let timeline = fx.timeline.task_timeline(task.id()).await.unwrap();
    let title = &timeline.entries[0].title;
    assert_eq!(title.chars().count(), 120);
    assert!(title.ends_with('…'));
}

#[tokio::test]
async fn unknown_task_is_not_found() {
    let fx = fixture().await;
    let err = fx
        .timeline
        .task_timeline(kas_domain::TaskId::from_uuid(uuid::Uuid::from_u128(99)))
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::NotFound { entity: "task", .. }));
}
