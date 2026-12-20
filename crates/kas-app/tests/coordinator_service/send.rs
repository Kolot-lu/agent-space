use super::*;
use kas_app::ProjectScope;
use kas_domain::AgentEventKind;

async fn user_message_texts(fx: &Fixture, agent_id: kas_domain::AgentId) -> Vec<String> {
    fx.deps
        .event_log
        .tail(agent_id, 0, 500)
        .await
        .expect("tail")
        .into_iter()
        .filter_map(|event| match event.kind {
            AgentEventKind::UserMessage { text, .. } => Some(text),
            _ => None,
        })
        .collect()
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
async fn send_to_busy_coordinator_queues_mailbox_note() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_project(&fx, "busy-note").await;
    let agent = fx
        .coordinator
        .ensure_started(project.id(), PermissionMode::Manual)
        .await
        .expect("ensure_started");
    // Bootstrap turn still running → status is Running / busy.
    fx.coordinator
        .send(project.id(), "follow-up while busy".to_owned(), None)
        .await
        .expect("send");
    let inbox = inbox_bodies(&fx, agent.id()).await;
    assert_eq!(inbox, vec!["follow-up while busy".to_owned()]);
    assert_eq!(
        user_message_texts(&fx, agent.id()).await,
        vec!["follow-up while busy".to_owned()],
        "busy path records exactly one UserMessage before mailbox delivery"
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

/// `send` checks the coordinator's cached `Idle` status before calling `send_input`, so it can
/// lose a race against the agent becoming busy again between the check and the actual prompt.
#[tokio::test]
async fn send_falls_back_to_mailbox_when_idle_check_loses_the_race() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_project(&fx, "idle-race").await;

    let agent = fx
        .coordinator
        .ensure_started(project.id(), PermissionMode::Manual)
        .await
        .expect("ensure_started");
    let session = fx
        .connector
        .session(agent.id())
        .expect("fake session for spawned coordinator");
    // The bootstrap turn is still running; finish it so the agent is `Idle` for `send`'s check.
    session.emit_turn_finished().await;

    // Simulate another turn starting between `send`'s `Idle` check and its `send_input` call.
    session.fail_next_prompt();

    fx.coordinator
        .send(project.id(), "user message".to_owned(), None)
        .await
        .expect("send falls back to the mailbox instead of failing");

    let inbox = inbox_bodies(&fx, agent.id()).await;
    assert!(
        inbox.contains(&"user message".to_owned()),
        "text lost on the race must be queued through the mailbox: {inbox:?}"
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
