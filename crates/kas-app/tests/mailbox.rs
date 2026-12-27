//! Unit tests for [`MailboxService`] delivery policy on in-memory fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

pub(crate) use kas_app::ProjectScope;
pub(crate) use kas_app::testing::{
    RecordingDeliverer, RecordingEventBus, RejectingConnector, RejectingWorkspace, memory_deps,
    sample_model,
};
pub(crate) use kas_app::{AppEvent, DeliveryPolicy, Deps, MailboxService, MessageDeliverer};
pub(crate) use kas_domain::{
    Agent, AgentCommand, AgentId, AgentKind, AgentName, MessageKind, PermissionMode, ProjectId,
    Recipient, RoleName, Sender,
};
pub(crate) use std::sync::Arc;
pub(crate) use uuid::Uuid;

pub(crate) struct Fixture {
    pub(crate) deps: Deps,
    pub(crate) bus: Arc<RecordingEventBus>,
    pub(crate) deliverer: Arc<RecordingDeliverer>,
    pub(crate) project: ProjectId,
}

pub(crate) fn test_deps(bus: Arc<RecordingEventBus>) -> Deps {
    memory_deps(
        bus,
        Arc::new(RejectingConnector),
        Arc::new(RejectingWorkspace),
    )
}

pub(crate) async fn save_agent(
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

pub(crate) fn idle_commands() -> Vec<AgentCommand> {
    vec![AgentCommand::Start, AgentCommand::SessionReady]
}

pub(crate) fn running_commands() -> Vec<AgentCommand> {
    vec![
        AgentCommand::Start,
        AgentCommand::SessionReady,
        AgentCommand::TurnStarted,
    ]
}

pub(crate) fn paused_commands() -> Vec<AgentCommand> {
    vec![
        AgentCommand::Start,
        AgentCommand::SessionReady,
        AgentCommand::TurnStarted,
        AgentCommand::Pause,
        AgentCommand::PauseCompleted,
    ]
}

pub(crate) fn fixture() -> Fixture {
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

pub(crate) fn mailbox(fx: &Fixture) -> MailboxService {
    MailboxService::new(
        fx.deps.clone(),
        Arc::clone(&fx.deliverer) as Arc<dyn MessageDeliverer>,
    )
}

pub(crate) async fn broadcast_note(
    service: &MailboxService,
    fx: &Fixture,
    from: Sender,
    subject: &str,
    body: &str,
) -> Vec<kas_domain::Message> {
    service
        .send(
            ProjectScope::Owner,
            fx.project,
            from,
            Recipient::Broadcast,
            MessageKind::Note,
            subject.into(),
            body.into(),
            None,
        )
        .await
        .unwrap()
}

pub(crate) async fn post_note(
    service: &MailboxService,
    fx: &Fixture,
    agent_id: AgentId,
    title: &str,
    body: &str,
) {
    service
        .send(
            ProjectScope::Owner,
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

pub(crate) fn mailbox_with_policy(fx: &Fixture, policy: DeliveryPolicy) -> MailboxService {
    MailboxService::with_policy(
        fx.deps.clone(),
        Arc::clone(&fx.deliverer) as Arc<dyn MessageDeliverer>,
        policy,
    )
}

pub(crate) async fn running_worker(fx: &Fixture) -> (Agent, MailboxService) {
    let agent = save_agent(&fx.deps, fx.project, "worker", "core", &running_commands()).await;
    (agent, mailbox(fx))
}

pub(crate) async fn idle_worker(fx: &Fixture) -> (Agent, MailboxService) {
    let agent = save_agent(&fx.deps, fx.project, "worker", "core", &idle_commands()).await;
    (agent, mailbox(fx))
}

pub(crate) fn assert_one_delivery_to(fx: &Fixture, agent: AgentId) {
    let recorded = fx.deliverer.recorded();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].0, agent);
}

pub(crate) async fn assert_inbox_cleared_after_delivery(
    fx: &Fixture,
    service: &MailboxService,
    agent: AgentId,
) {
    assert_eq!(fx.deliverer.recorded().len(), 1);
    assert_eq!(service.inbox(agent, true).await.unwrap().len(), 0);
}

#[path = "mailbox/broadcast.rs"]
mod broadcast;
#[path = "mailbox/delivery.rs"]
mod delivery;
#[path = "mailbox/loop_guard.rs"]
mod loop_guard;
#[path = "support/same_missing.rs"]
mod same_missing;
#[path = "mailbox/scope.rs"]
mod scope;
