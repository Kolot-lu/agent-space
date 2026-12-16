//! Unit tests for [`MailboxService`] delivery policy on in-memory fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::testing::{
    RecordingDeliverer, RecordingEventBus, RejectingConnector, RejectingWorkspace, memory_deps,
    sample_model,
};
use kas_app::{AppEvent, DeliveryPolicy, Deps, MailboxService, MessageDeliverer};
use kas_domain::{
    Agent, AgentCommand, AgentId, AgentKind, AgentName, MessageKind, PermissionMode, ProjectId,
    Recipient, RoleName, Sender,
};
use std::sync::Arc;
use uuid::Uuid;

struct Fixture {
    deps: Deps,
    bus: Arc<RecordingEventBus>,
    deliverer: Arc<RecordingDeliverer>,
    project: ProjectId,
}

fn test_deps(bus: Arc<RecordingEventBus>) -> Deps {
    memory_deps(
        bus,
        Arc::new(RejectingConnector),
        Arc::new(RejectingWorkspace),
    )
}

async fn save_agent(
    deps: &Deps,
    project: ProjectId,
    name: &str,
    role: &str,
    commands: &[AgentCommand],
) -> Agent {
    let id = AgentId::from_uuid(deps.ids.next_uuid());
    let mut agent = Agent::new(
        id,
        project,
        AgentName::new(name).unwrap(),
        RoleName::new(role).unwrap(),
        AgentKind::Worker,
        sample_model(),
        PermissionMode::Manual,
    );
    for command in commands {
        agent.apply(command.clone()).unwrap();
    }
    deps.agents.save(&agent).await.unwrap();
    agent
}

fn idle_commands() -> Vec<AgentCommand> {
    vec![AgentCommand::Start, AgentCommand::SessionReady]
}

fn running_commands() -> Vec<AgentCommand> {
    vec![
        AgentCommand::Start,
        AgentCommand::SessionReady,
        AgentCommand::TurnStarted,
    ]
}

fn paused_commands() -> Vec<AgentCommand> {
    vec![
        AgentCommand::Start,
        AgentCommand::SessionReady,
        AgentCommand::TurnStarted,
        AgentCommand::Pause,
        AgentCommand::PauseCompleted,
    ]
}

fn fixture() -> Fixture {
    let bus = Arc::new(RecordingEventBus::new());
    let deps = test_deps(Arc::clone(&bus));
    let deliverer = Arc::new(RecordingDeliverer::new());
    let project = ProjectId::from_uuid(Uuid::from_u128(900));
    Fixture {
        deps,
        bus,
        deliverer,
        project,
    }
}

fn mailbox(fx: &Fixture) -> MailboxService {
    MailboxService::new(
        fx.deps.clone(),
        Arc::clone(&fx.deliverer) as Arc<dyn MessageDeliverer>,
    )
}

async fn post_note(
    service: &MailboxService,
    fx: &Fixture,
    agent_id: AgentId,
    title: &str,
    body: &str,
) {
    service
        .send(
            fx.project,
            Sender::User,
            Recipient::Agent { id: agent_id },
            MessageKind::Note,
            title.into(),
            body.into(),
            None,
        )
        .await
        .unwrap();
}

fn mailbox_with_policy(fx: &Fixture, policy: DeliveryPolicy) -> MailboxService {
    MailboxService::with_policy(
        fx.deps.clone(),
        Arc::clone(&fx.deliverer) as Arc<dyn MessageDeliverer>,
        policy,
    )
}

#[tokio::test]
async fn idle_delivers_immediately() {
    let fx = fixture();
    let agent = save_agent(&fx.deps, fx.project, "worker", "core", &idle_commands()).await;
    let service = mailbox(&fx);
    post_note(&service, &fx, agent.id(), "hello", "please read").await;
    let messages = service.inbox(agent.id(), false).await.unwrap();
    assert_eq!(messages.len(), 1);
    let recorded = fx.deliverer.recorded();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].0, agent.id());
    assert!(recorded[0].1.contains("hello"));
    assert!(recorded[0].1.contains("please read"));
}

#[tokio::test]
async fn running_waits_until_turn_finished() {
    let fx = fixture();
    let agent = save_agent(&fx.deps, fx.project, "worker", "core", &running_commands()).await;
    let service = mailbox(&fx);
    post_note(&service, &fx, agent.id(), "later", "wait for turn").await;
    assert_eq!(fx.deliverer.recorded().len(), 0);
    service.on_turn_finished(agent.id()).await.unwrap();
    let recorded = fx.deliverer.recorded();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].0, agent.id());
}

#[tokio::test]
async fn paused_holds() {
    let fx = fixture();
    let agent = save_agent(&fx.deps, fx.project, "worker", "core", &paused_commands()).await;
    let service = mailbox(&fx);
    post_note(&service, &fx, agent.id(), "hold", "stay in inbox").await;
    service.on_turn_finished(agent.id()).await.unwrap();
    assert_eq!(fx.deliverer.recorded().len(), 0);
    let inbox = service.inbox(agent.id(), true).await.unwrap();
    assert_eq!(inbox.len(), 1);
}

#[tokio::test]
async fn loop_guard_trips() {
    let fx = fixture();
    let agent = save_agent(&fx.deps, fx.project, "worker", "core", &idle_commands()).await;
    let service = mailbox_with_policy(
        &fx,
        DeliveryPolicy {
            max_auto_deliveries_per_hour: 2,
        },
    );
    for i in 1..=3 {
        service
            .send(
                fx.project,
                Sender::User,
                Recipient::Agent { id: agent.id() },
                MessageKind::Note,
                format!("msg-{i}"),
                format!("body-{i}"),
                None,
            )
            .await
            .unwrap();
    }
    assert_eq!(fx.deliverer.recorded().len(), 2);
}

#[tokio::test]
async fn delivered_messages_are_marked_read_once() {
    let fx = fixture();
    let agent = save_agent(&fx.deps, fx.project, "worker", "core", &running_commands()).await;
    let service = mailbox(&fx);
    post_note(&service, &fx, agent.id(), "once", "deliver me").await;
    assert_eq!(fx.deliverer.recorded().len(), 0);
    service.on_turn_finished(agent.id()).await.unwrap();
    service.on_turn_finished(agent.id()).await.unwrap();
    service.on_turn_finished(agent.id()).await.unwrap();
    assert_eq!(fx.deliverer.recorded().len(), 1);
    assert_eq!(service.inbox(agent.id(), true).await.unwrap().len(), 0);
}

#[tokio::test]
async fn each_turn_delivers_only_new_unread_notes() {
    let fx = fixture();
    let agent = save_agent(&fx.deps, fx.project, "worker", "core", &running_commands()).await;
    let service = mailbox(&fx);
    post_note(&service, &fx, agent.id(), "first", "note-a").await;
    service.on_turn_finished(agent.id()).await.unwrap();
    post_note(&service, &fx, agent.id(), "second", "note-b").await;
    service.on_turn_finished(agent.id()).await.unwrap();
    let recorded = fx.deliverer.recorded();
    assert_eq!(recorded.len(), 2);
    assert!(recorded[0].1.contains("note-a"));
    assert!(!recorded[0].1.contains("note-b"));
    assert!(recorded[1].1.contains("note-b"));
    assert!(!recorded[1].1.contains("note-a"));
}

#[tokio::test]
async fn failed_delivery_leaves_message_unread_for_retry() {
    let fx = fixture();
    let agent = save_agent(&fx.deps, fx.project, "worker", "core", &running_commands()).await;
    let service = mailbox(&fx);
    post_note(&service, &fx, agent.id(), "retry", "keep unread").await;
    fx.deliverer.fail_next();
    let err = service
        .on_turn_finished(agent.id())
        .await
        .expect_err("delivery must fail");
    assert!(matches!(err, kas_app::AppError::Runtime(_)));
    assert_eq!(fx.deliverer.recorded().len(), 0);
    assert_eq!(service.inbox(agent.id(), true).await.unwrap().len(), 1);
    service.on_turn_finished(agent.id()).await.unwrap();
    assert_eq!(fx.deliverer.recorded().len(), 1);
    assert_eq!(service.inbox(agent.id(), true).await.unwrap().len(), 0);
}

#[tokio::test]
async fn broadcast_fans_out() {
    let fx = fixture();
    let a = save_agent(&fx.deps, fx.project, "alpha", "core", &idle_commands()).await;
    let b = save_agent(&fx.deps, fx.project, "beta", "ui", &idle_commands()).await;
    let service = mailbox(&fx);
    let messages = service
        .send(
            fx.project,
            Sender::System,
            Recipient::Broadcast,
            MessageKind::Note,
            "all".into(),
            "everyone".into(),
            None,
        )
        .await
        .unwrap();
    assert_eq!(messages.len(), 2);
    let saved = fx
        .bus
        .published()
        .into_iter()
        .filter(|event| matches!(event, AppEvent::MessageSaved { .. }))
        .count();
    // One save per fan-out row, plus one mark_read save per successful auto-delivery.
    assert_eq!(saved, 4);
    let ids: Vec<AgentId> = messages
        .iter()
        .filter_map(|message| match message.to() {
            Recipient::Agent { id } => Some(*id),
            _ => None,
        })
        .collect();
    assert!(ids.contains(&a.id()));
    assert!(ids.contains(&b.id()));
    assert_eq!(fx.deliverer.recorded().len(), 2);
}

#[tokio::test]
async fn broadcast_skips_sender_and_rejects_empty() {
    let fx = fixture();
    let sender = save_agent(&fx.deps, fx.project, "coord", "lead", &idle_commands()).await;
    let peer = save_agent(&fx.deps, fx.project, "worker", "core", &idle_commands()).await;
    let service = mailbox(&fx);
    let messages = service
        .send(
            fx.project,
            Sender::Agent { id: sender.id() },
            Recipient::Broadcast,
            MessageKind::Note,
            "plan".into(),
            "first plan".into(),
            None,
        )
        .await
        .unwrap();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].to(), &Recipient::Agent { id: peer.id() });
    assert_eq!(service.inbox(sender.id(), false).await.unwrap().len(), 0);
    assert_eq!(service.inbox(peer.id(), false).await.unwrap().len(), 1);

    let alone = fixture();
    let only = save_agent(&alone.deps, alone.project, "solo", "lead", &idle_commands()).await;
    let alone_service = mailbox(&alone);
    let err = alone_service
        .send(
            alone.project,
            Sender::Agent { id: only.id() },
            Recipient::Broadcast,
            MessageKind::Note,
            "echo".into(),
            "to myself".into(),
            None,
        )
        .await
        .expect_err("broadcast to self only must fail");
    assert!(
        matches!(
            err,
            kas_app::AppError::Validation(ref msg)
                if msg.contains("no other agent in this project receives broadcasts yet")
        ),
        "{err:?}"
    );
    assert_eq!(
        alone_service.inbox(only.id(), false).await.unwrap().len(),
        0
    );
    let role_err = alone_service
        .send(
            alone.project,
            Sender::Agent { id: only.id() },
            Recipient::Role {
                name: RoleName::new("lead").unwrap(),
            },
            MessageKind::Note,
            "echo".into(),
            "to my own role".into(),
            None,
        )
        .await
        .expect_err("role fan-out to self only must fail");
    assert!(
        matches!(
            role_err,
            kas_app::AppError::Validation(ref msg) if msg.contains("has the role `lead`")
        ),
        "{role_err:?}"
    );

    let self_dm = alone_service
        .send(
            alone.project,
            Sender::Agent { id: only.id() },
            Recipient::Agent { id: only.id() },
            MessageKind::Note,
            "self".into(),
            "allowed".into(),
            None,
        )
        .await
        .unwrap();
    assert_eq!(self_dm.len(), 1);
}
