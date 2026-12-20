use super::*;
use kas_app::ProjectScope;

#[tokio::test]
async fn send_back_validates_and_notifies() {
    let fx = fixture().await;
    let _coord = seed_coord(&fx).await;
    let worker = seed_agent(&fx, "worker", AgentKind::Worker, None).await;
    let task = task_in_review(&fx, Some(worker.id())).await;

    let err = fx
        .review
        .send_back(ProjectScope::Owner, task.id(), "   ".into())
        .await
        .expect_err("empty");
    assert!(matches!(err, AppError::Validation(_)));

    let updated = fx
        .review
        .send_back(ProjectScope::Owner, task.id(), "please fix tests".into())
        .await
        .expect("send_back");
    assert_eq!(updated.status(), &TaskStatus::InProgress);

    let inbox = fx.mailbox.inbox(worker.id(), false).await.expect("inbox");
    assert!(
        inbox
            .iter()
            .any(|m| m.body().contains("Changes requested") && m.from() == &Sender::User)
    );
    let coord = fx
        .deps
        .agents
        .list_by_project(fx.project)
        .await
        .expect("list")
        .into_iter()
        .find(|a| a.kind() == AgentKind::Coordinator)
        .expect("coord");
    let coord_inbox = fx.mailbox.inbox(coord.id(), false).await.expect("coord");
    assert!(
        coord_inbox
            .iter()
            .any(|m| m.body().contains("sent back") && m.kind() == MessageKind::Note)
    );
}
