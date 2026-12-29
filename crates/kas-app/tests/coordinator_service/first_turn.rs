//! A note that reaches a coordinator while it is being spawned must not take its first turn.

use super::*;
use kas_app::{AgentChange, AgentRepo, AppResult, ProjectScope};
use kas_domain::{
    Agent, AgentId, AgentName, AgentStatus, MessageKind, ProjectId, Recipient, Sender,
};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// Agent store that mails one note to the coordinator the moment it is first saved: the
/// window in which background onboarding finished on CI, between the spawn and the bootstrap.
struct NoteOnFirstSave {
    inner: Arc<dyn AgentRepo>,
    mailbox: OnceLock<Arc<MailboxService>>,
    fired: AtomicBool,
}

#[async_trait::async_trait]
impl AgentRepo for NoteOnFirstSave {
    async fn get(&self, id: AgentId) -> AppResult<Option<Agent>> {
        self.inner.get(id).await
    }

    async fn list_by_project(&self, project: ProjectId) -> AppResult<Vec<Agent>> {
        self.inner.list_by_project(project).await
    }

    async fn list_all_by_project(&self, project: ProjectId) -> AppResult<Vec<Agent>> {
        self.inner.list_all_by_project(project).await
    }

    async fn find_by_name(&self, project: ProjectId, name: &AgentName) -> AppResult<Option<Agent>> {
        self.inner.find_by_name(project, name).await
    }

    async fn save(&self, agent: &Agent) -> AppResult<()> {
        self.inner.save(agent).await?;
        let Some(mailbox) = self.mailbox.get() else {
            return Ok(());
        };
        if agent.kind() != AgentKind::Coordinator || self.fired.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let project = agent.project_id();
        mailbox
            .send(
                ProjectScope::Project(project),
                project,
                Sender::System,
                Recipient::Agent { id: agent.id() },
                MessageKind::Note,
                "onboarding".to_owned(),
                "onboarding finished in the background".to_owned(),
                None,
            )
            .await
            .map(|_| ())
    }

    async fn update(&self, id: AgentId, change: AgentChange) -> AppResult<Agent> {
        self.inner.update(id, change).await
    }

    async fn delete(&self, id: AgentId) -> AppResult<()> {
        self.inner.delete(id).await
    }
}

#[tokio::test]
async fn note_during_spawn_waits_for_the_bootstrap_turn() {
    let hooked = OnceLock::new();
    let fx = fixture_with("fake-default", |mut deps| {
        let repo = Arc::new(NoteOnFirstSave {
            inner: Arc::clone(&deps.agents),
            mailbox: OnceLock::new(),
            fired: AtomicBool::new(false),
        });
        deps.agents = Arc::clone(&repo) as Arc<dyn AgentRepo>;
        let _ = hooked.set(repo);
        deps
    })
    .await;
    let repo = hooked.get().expect("hooked repo");
    let _ = repo.mailbox.set(Arc::clone(&fx.mailbox));
    let (_git, project) = make_project(&fx, "busy-first").await;

    fx.coordinator
        .send(project.id(), "hello right after create".to_owned(), None)
        .await
        .expect("the user's first message must not fail");
    assert!(
        repo.fired.load(Ordering::SeqCst),
        "note was mailed mid-spawn"
    );

    let agent = coordinator_on(&fx, project.id()).await;
    assert!(matches!(agent.status(), AgentStatus::Running));
    let session = fx.connector.session(agent.id()).expect("session");
    let prompts = session.record().prompts;
    assert_eq!(prompts.len(), 1, "only the bootstrap so far: {prompts:?}");
    assert!(
        prompts[0].contains("You coordinate coding agents"),
        "{}",
        prompts[0]
    );
    assert!(
        prompts[0].contains("hello right after create"),
        "{}",
        prompts[0]
    );
    let unread = fx.mailbox.inbox(agent.id(), true).await.expect("inbox");
    assert_eq!(unread.len(), 1, "the note waits in the inbox: {unread:?}");

    session.emit_turn_finished().await;
    for _ in 0..1_000 {
        if session.record().prompts.len() > 1 {
            break;
        }
        tokio::task::yield_now().await;
    }
    let prompts = session.record().prompts;
    assert_eq!(
        prompts.len(),
        2,
        "note delivered after the turn: {prompts:?}"
    );
    assert!(
        prompts[1].contains("onboarding finished in the background"),
        "{}",
        prompts[1]
    );
}
