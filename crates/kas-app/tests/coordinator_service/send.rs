use super::*;
use kas_app::{ProjectScope, PromptDelivery};

async fn user_message_texts(fx: &Fixture, agent_id: kas_domain::AgentId) -> Vec<String> {
    crate::user_messages::user_message_texts(&fx.deps, agent_id).await
}

async fn user_messages_are_empty(fx: &Fixture, agent_id: kas_domain::AgentId) -> bool {
    user_message_texts(fx, agent_id).await.is_empty()
}

async fn inbox_bodies(fx: &Fixture, agent_id: kas_domain::AgentId) -> Vec<String> {
    fx.mailbox
        .inbox(agent_id, true)
        .await
        .expect("inbox")
        .into_iter()
        .map(|message| message.body().to_owned())
        .collect()
}

async fn ensure_idle_coordinator(
    fx: &Fixture,
    name: &str,
) -> (tempfile::TempDir, kas_domain::Project, kas_domain::Agent) {
    let (git, project) = make_project(fx, name).await;
    let agent = fx
        .coordinator
        .ensure_started(project.id(), PermissionMode::Manual)
        .await
        .expect("ensure_started");
    fx.connector
        .session(agent.id())
        .expect("session")
        .emit_turn_finished()
        .await;
    (git, project, agent)
}

#[tokio::test]
async fn send_spawns_with_bootstrap_and_user_text_no_mailbox() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_project(&fx, "first-msg").await;
    fx.coordinator
        .send(project.id(), "set up the project".to_owned(), None)
        .await
        .expect("send");
    let agent = coordinator_on(&fx, project.id()).await;
    let session = fx
        .connector
        .session(agent.id())
        .expect("fake session for spawned coordinator");
    let prompts = session.record().prompts;
    assert_eq!(
        prompts.len(),
        1,
        "new coordinator must get exactly one prompt: {prompts:?}"
    );
    assert!(
        prompts[0].contains("You coordinate coding agents"),
        "prompt must include bootstrap: {}",
        prompts[0]
    );
    assert!(
        prompts[0].contains("The user's first message:\nset up the project"),
        "prompt must include the user text: {}",
        prompts[0]
    );
    let inbox = fx.mailbox.inbox(agent.id(), false).await.expect("inbox");
    assert_eq!(
        inbox.len(),
        0,
        "first message must not go to the mailbox: {inbox:?}"
    );
    assert_eq!(
        user_message_texts(&fx, agent.id()).await,
        vec!["set up the project".to_owned()],
        "exactly one UserMessage before delivery"
    );
}

#[tokio::test]
async fn send_to_busy_coordinator_queues_until_the_turn_ends() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_project(&fx, "busy-note").await;
    let agent = fx
        .coordinator
        .ensure_started(project.id(), PermissionMode::Manual)
        .await
        .expect("ensure_started");
    // Bootstrap turn still running → status is Running / busy.
    let delivery = fx
        .coordinator
        .send(project.id(), "follow-up while busy".to_owned(), None)
        .await
        .expect("send");
    assert!(matches!(delivery, PromptDelivery::QueuedForTurn { .. }));
    assert_eq!(inbox_bodies(&fx, agent.id()).await, Vec::<String>::new());
    let queued = fx
        .agents
        .queued_prompts(ProjectScope::Owner, agent.id())
        .await
        .expect("queue");
    assert_eq!(queued.len(), 1);
    assert!(
        user_messages_are_empty(&fx, agent.id()).await,
        "recorded when the coordinator receives it"
    );
}

#[tokio::test]
async fn send_to_idle_coordinator_records_one_user_message() {
    let fx = fixture("fake-default").await;
    let (_git, project, agent) = ensure_idle_coordinator(&fx, "idle-note").await;
    assert!(
        user_message_texts(&fx, agent.id()).await.is_empty(),
        "bootstrap alone must not record UserMessage"
    );
    fx.coordinator
        .send(project.id(), "hello while idle".to_owned(), None)
        .await
        .expect("send");
    assert_eq!(
        user_message_texts(&fx, agent.id()).await,
        vec!["hello while idle".to_owned()]
    );
}

#[tokio::test]
async fn ensure_started_bootstrap_records_no_user_message() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_project(&fx, "boot-only").await;
    let agent = fx
        .coordinator
        .ensure_started(project.id(), PermissionMode::Manual)
        .await
        .expect("ensure_started");
    assert_eq!(
        user_message_texts(&fx, agent.id()).await,
        Vec::<String>::new()
    );
}

#[tokio::test]
async fn direct_send_input_does_not_record_user_message() {
    let fx = fixture("fake-default").await;
    let (_git, _project, agent) = ensure_idle_coordinator(&fx, "digest").await;
    fx.agents
        .send_input(
            ProjectScope::Owner,
            agent.id(),
            "mailbox digest body".to_owned(),
        )
        .await
        .expect("digest prompt");
    assert!(
        user_message_texts(&fx, agent.id()).await.is_empty(),
        "bootstrap/digest prompts via AgentService::send_input must not record UserMessage"
    );
}

/// A prompt refused because a turn just started waits in the queue instead of failing.
#[tokio::test]
async fn send_queues_when_the_idle_coordinator_turns_busy() {
    let fx = fixture("fake-default").await;
    let (_git, project, agent) = ensure_idle_coordinator(&fx, "idle-race").await;
    let session = fx
        .connector
        .session(agent.id())
        .expect("fake session for spawned coordinator");
    // Simulate another turn starting between the status check and the prompt.
    session.fail_next_prompt();
    let delivery = fx
        .coordinator
        .send(project.id(), "user message".to_owned(), None)
        .await
        .expect("send queues instead of failing");
    assert!(matches!(delivery, PromptDelivery::QueuedForTurn { .. }));
    assert_eq!(
        user_message_texts(&fx, agent.id()).await,
        vec!["user message".to_owned()]
    );
}

#[tokio::test]
async fn send_with_some_auto_spawns_with_auto() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_project(&fx, "spawn-auto").await;
    fx.coordinator
        .send(project.id(), "hello".to_owned(), Some(PermissionMode::Auto))
        .await
        .expect("send");
    assert_eq!(
        coordinator_on(&fx, project.id()).await.permission_mode(),
        PermissionMode::Auto
    );
}

#[tokio::test]
async fn send_with_none_spawns_manual() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_project(&fx, "spawn-manual").await;
    fx.coordinator
        .send(project.id(), "hello".to_owned(), None)
        .await
        .expect("send");
    assert_eq!(
        coordinator_on(&fx, project.id()).await.permission_mode(),
        PermissionMode::Manual
    );
}

#[tokio::test]
async fn send_keeps_existing_coordinator_mode() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_project(&fx, "keep-mode").await;
    let first = fx
        .coordinator
        .ensure_started(project.id(), PermissionMode::Manual)
        .await
        .expect("ensure_started");
    assert_eq!(first.permission_mode(), PermissionMode::Manual);
    fx.connector
        .session(first.id())
        .expect("session")
        .emit_turn_finished()
        .await;
    fx.coordinator
        .send(project.id(), "again".to_owned(), Some(PermissionMode::Auto))
        .await
        .expect("send");
    let again = fx
        .deps
        .agents
        .get(first.id())
        .await
        .expect("get")
        .expect("exists");
    assert_eq!(again.permission_mode(), PermissionMode::Manual);
}

#[tokio::test]
async fn send_to_a_paused_coordinator_makes_it_go_on() {
    let fx = fixture("fake-default").await;
    let (_git, project, agent) = ensure_idle_coordinator(&fx, "paused-coordinator").await;
    let scope = ProjectScope::Project(project.id());
    fx.agents
        .send_input(scope, agent.id(), "working".to_owned())
        .await
        .expect("prompt");
    fx.agents.pause(scope, agent.id()).await.expect("pause");

    fx.coordinator
        .send(project.id(), "are you there".to_owned(), None)
        .await
        .expect("send");

    let coordinator = coordinator_on(&fx, project.id()).await;
    assert_eq!(coordinator.status(), &kas_domain::AgentStatus::Running);
    let prompts = fx
        .connector
        .session(agent.id())
        .expect("session")
        .record()
        .prompts;
    assert!(
        prompts
            .last()
            .is_some_and(|last| last.contains("are you there")),
        "{prompts:?}"
    );
    assert_eq!(inbox_bodies(&fx, agent.id()).await, Vec::<String>::new());
}
