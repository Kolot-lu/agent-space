use super::*;
use kas_app::Clock;
use kas_domain::{AgentEventKind, TaskCommand};

async fn assign_and_start(fx: &Fixture, task: kas_domain::TaskId, worker: kas_domain::AgentId) {
    fx.tasks
        .assign(kas_app::ProjectScope::Owner, task, Some(worker))
        .await
        .expect("assign");
    fx.tasks
        .apply(kas_app::ProjectScope::Owner, task, TaskCommand::Start)
        .await
        .expect("start");
}

fn mailbox(fx: &Fixture) -> Arc<MailboxService> {
    Arc::new(MailboxService::new(
        fx.deps.clone(),
        Arc::new(NoopDeliverer) as Arc<dyn kas_app::MessageDeliverer>,
    ))
}

#[tokio::test]
async fn start_and_approve_record_task_times() {
    let fx = fixture("times").await;
    let review = ReviewService::new(fx.deps.clone(), mailbox(&fx));
    let task = make_task(&fx, "work").await;
    let started = fx
        .tasks
        .apply(kas_app::ProjectScope::Owner, task.id(), TaskCommand::Start)
        .await
        .expect("start");
    assert_eq!(started.started_at(), Some(fx.clock.now()));
    fx.tasks
        .apply(
            kas_app::ProjectScope::Owner,
            task.id(),
            TaskCommand::SubmitForReview,
        )
        .await
        .expect("review");
    fx.clock.advance(std::time::Duration::from_secs(5));
    review.approve(task.id()).await.expect("approve");
    let done = fx
        .tasks
        .get(kas_app::ProjectScope::Owner, task.id())
        .await
        .expect("get");
    assert_eq!(done.finished_at(), Some(fx.clock.now()));
}

#[tokio::test]
async fn two_turns_add_active_time_on_assignee_task() {
    let fx = fixture_mcp("turns").await;
    let agents = AgentService::new(fx.deps.clone(), mailbox(&fx));
    let worker = agents
        .spawn(
            fx.project,
            AgentName::new("worker").expect("name"),
            RoleName::new("core").expect("role"),
            AgentKind::Worker,
            sample_model(),
            PermissionMode::Manual,
        )
        .await
        .expect("spawn");
    let task = make_task(&fx, "turn-work").await;
    assign_and_start(&fx, task.id(), worker.id()).await;
    let session = fx.connector.session(worker.id()).expect("session");
    agents
        .send_input(kas_app::ProjectScope::Owner, worker.id(), "go".into())
        .await
        .expect("prompt");
    session
        .emit(AgentEventKind::AssistantText {
            text: "working".into(),
        })
        .await;
    fx.clock.advance(std::time::Duration::from_secs(3));
    session.emit_turn_finished().await;
    agents
        .send_input(kas_app::ProjectScope::Owner, worker.id(), "again".into())
        .await
        .expect("prompt 2");
    session
        .emit(AgentEventKind::AssistantText {
            text: "more".into(),
        })
        .await;
    fx.clock.advance(std::time::Duration::from_secs(4));
    session.emit_turn_finished().await;
    let stored = fx
        .tasks
        .get(kas_app::ProjectScope::Owner, task.id())
        .await
        .expect("get");
    assert_eq!(stored.time_active(), std::time::Duration::from_secs(7));
}
