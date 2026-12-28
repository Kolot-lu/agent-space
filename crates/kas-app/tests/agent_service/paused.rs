//! A paused agent goes on when the user writes or presses Resume; everything else waits.

use super::*;
use kas_app::{PromptDelivery, build_agent_graph};

/// The text a resume sends when nothing else waits.
const GO_ON: &str = "You were paused and are resumed now";

struct Paused {
    fx: Fixture,
    _git: tempfile::TempDir,
    service: Arc<AgentService>,
    mailbox: Arc<MailboxService>,
    agent: Agent,
}

/// A worker paused in the middle of a turn, with mail delivered into its own session.
async fn paused() -> Paused {
    let fx = fixture();
    let (git, project) = create_project(&fx).await.unwrap();
    let (service, mailbox) = build_agent_graph(fx.deps.clone());
    let agent = spawn_kind(&service, project.id(), "worker", AgentKind::Worker).await;
    service
        .send_input(ProjectScope::Owner, agent.id(), "busy".into())
        .await
        .unwrap();
    service
        .pause(ProjectScope::Owner, agent.id())
        .await
        .unwrap();
    Paused {
        fx,
        _git: git,
        service,
        mailbox,
        agent,
    }
}

impl Paused {
    fn prompts(&self) -> Vec<String> {
        self.fx
            .connector
            .session(self.agent.id())
            .unwrap()
            .record()
            .prompts
    }

    fn last_prompt(&self) -> String {
        self.prompts().last().cloned().unwrap_or_default()
    }

    async fn status(&self) -> AgentStatus {
        agent_row(&self.service, self.agent.id())
            .await
            .status()
            .clone()
    }

    async fn tell(&self, text: &str) -> PromptDelivery {
        self.service
            .send_user_input(
                ProjectScope::Owner,
                self.agent.id(),
                text.into(),
                Vec::new(),
            )
            .await
            .unwrap()
    }

    async fn resume(&self) -> Agent {
        self.service
            .resume(ProjectScope::Owner, self.agent.id())
            .await
            .unwrap()
    }

    async fn peer_says(&self, text: &str) -> PromptDelivery {
        self.service
            .send_or_queue(ProjectScope::Owner, self.agent.id(), text.into())
            .await
            .unwrap()
    }

    /// A daemon started again over the same storage: the agent is paused and has no session.
    fn restart_daemon(&mut self) {
        let (service, mailbox) = build_agent_graph(self.fx.deps.clone());
        self.service = service;
        self.mailbox = mailbox;
    }
}

#[tokio::test]
async fn resume_with_nothing_waiting_tells_the_agent_to_go_on() {
    let t = paused().await;
    assert_eq!(t.resume().await.status(), &AgentStatus::Running);
    assert!(t.last_prompt().contains(GO_ON), "{:?}", t.prompts());
    t.fx.connector
        .session(t.agent.id())
        .unwrap()
        .emit_turn_finished()
        .await;
    assert_eq!(t.status().await, AgentStatus::Idle);
}

#[tokio::test]
async fn resume_sends_what_is_queued_and_nothing_more() {
    let t = paused().await;
    let delivery = t.peer_says("from a peer").await;
    assert!(matches!(delivery, PromptDelivery::QueuedForTurn { .. }));
    assert_eq!(t.status().await, AgentStatus::Paused);
    assert_eq!(t.prompts().len(), 1, "a paused agent gets no prompt");

    assert_eq!(t.resume().await.status(), &AgentStatus::Running);
    assert!(t.last_prompt().contains("from a peer"), "{:?}", t.prompts());
    assert!(!t.last_prompt().contains(GO_ON));
}

#[tokio::test]
async fn resume_delivers_held_mail() {
    let t = paused().await;
    t.mailbox
        .send(
            ProjectScope::Owner,
            t.agent.project_id(),
            Sender::System,
            Recipient::Agent { id: t.agent.id() },
            MessageKind::Note,
            "notice".into(),
            "the build finished".into(),
            None,
        )
        .await
        .unwrap();
    assert_eq!(t.prompts().len(), 1, "mail is held while paused");

    assert_eq!(t.resume().await.status(), &AgentStatus::Running);
    assert!(
        t.last_prompt().contains("the build finished"),
        "{:?}",
        t.prompts()
    );
    assert!(!t.last_prompt().contains(GO_ON));
}

#[tokio::test]
async fn a_message_makes_a_paused_agent_go_on_with_the_queue() {
    let t = paused().await;
    t.peer_says("from a peer").await;
    assert_eq!(t.tell("go on please").await, PromptDelivery::Sent);
    assert_eq!(t.status().await, AgentStatus::Running);
    let prompt = t.last_prompt();
    assert!(
        prompt.contains("from a peer") && prompt.contains("go on please"),
        "{prompt}"
    );
}

#[tokio::test]
async fn a_direct_prompt_to_a_paused_agent_is_refused() {
    let t = paused().await;
    let err = t
        .service
        .send_input(ProjectScope::Owner, t.agent.id(), "sneak in".into())
        .await
        .expect_err("paused");
    assert!(matches!(err, kas_app::AppError::Busy(_)), "{err:?}");
    assert_eq!(t.prompts().len(), 1);
    assert_eq!(t.status().await, AgentStatus::Paused);
}

#[tokio::test]
async fn a_message_after_a_restart_wakes_a_paused_agent() {
    let mut t = paused().await;
    t.restart_daemon();
    assert_eq!(t.tell("are you there").await, PromptDelivery::Sent);
    assert_eq!(t.status().await, AgentStatus::Running);
    assert!(t.last_prompt().contains("are you there"));
}

#[tokio::test]
async fn resume_after_a_restart_starts_a_session_and_goes_on() {
    let mut t = paused().await;
    t.restart_daemon();
    assert_eq!(t.resume().await.status(), &AgentStatus::Running);
    assert!(t.last_prompt().contains(GO_ON), "{:?}", t.prompts());
}

#[tokio::test]
async fn with_no_free_slot_a_paused_agent_waits_in_the_start_queue() {
    let mut t = paused().await;
    t.restart_daemon();
    // Another worker, only just idle, holds the one slot.
    t.fx.connector.assign_pids();
    t.service.set_live_cap(1);
    spawn_kind(&t.service, t.agent.project_id(), "other", AgentKind::Worker).await;

    let delivery = t.tell("when you can").await;
    assert!(
        matches!(delivery, PromptDelivery::Queued { .. }),
        "{delivery:?}"
    );
    assert_eq!(t.status().await, AgentStatus::Asleep);
}

#[tokio::test]
async fn the_late_end_of_the_paused_turn_is_not_the_new_one() {
    let t = paused().await;
    t.resume().await;
    let session = t.fx.connector.session(t.agent.id()).unwrap();
    session.hold_cancelled_turn();
    t.service
        .pause(ProjectScope::Owner, t.agent.id())
        .await
        .unwrap();
    let before = t.prompts().len();

    let service = Arc::clone(&t.service);
    let id = t.agent.id();
    let sending = tokio::spawn(async move {
        service
            .send_user_input(ProjectScope::Owner, id, "new work".into(), Vec::new())
            .await
    });
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
    assert_eq!(t.status().await, AgentStatus::Paused);
    assert_eq!(t.prompts().len(), before, "waits for the old turn to end");

    session.emit_cancelled_turn().await;
    sending.await.unwrap().unwrap();
    assert_eq!(t.status().await, AgentStatus::Running);
    assert!(t.last_prompt().contains("new work"));
}

#[tokio::test(start_paused = true)]
async fn a_cancel_that_never_ends_gets_another_session() {
    let t = paused().await;
    t.resume().await;
    let stuck = t.fx.connector.session(t.agent.id()).unwrap();
    stuck.hold_cancelled_turn();
    t.service
        .pause(ProjectScope::Owner, t.agent.id())
        .await
        .unwrap();

    assert_eq!(t.tell("still there").await, PromptDelivery::Sent);
    assert!(stuck.record().closed);
    assert_eq!(t.status().await, AgentStatus::Running);
    assert!(t.last_prompt().contains("still there"));
}
