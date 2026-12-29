//! A change to an agent does not undo another one that was stored meanwhile.

use super::*;
use kas_app::{AgentChange, AgentRepo};
use kas_domain::{AgentEventKind, ContextUsage, ProjectId};
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::Notify;

/// Agent store that holds one load until the test lets it go, so that something else can
/// happen between a load and the save that follows it.
struct HoldLoad {
    inner: Arc<dyn AgentRepo>,
    armed: AtomicBool,
    held: Notify,
    release: Notify,
}

#[async_trait::async_trait]
impl AgentRepo for HoldLoad {
    async fn get(&self, id: AgentId) -> AppResult<Option<Agent>> {
        let loaded = self.inner.get(id).await?;
        if self.armed.swap(false, Ordering::SeqCst) {
            self.held.notify_one();
            self.release.notified().await;
        }
        Ok(loaded)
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
        self.inner.save(agent).await
    }

    async fn update(&self, id: AgentId, change: AgentChange) -> AppResult<Agent> {
        self.inner.update(id, change).await
    }

    async fn delete(&self, id: AgentId) -> AppResult<()> {
        self.inner.delete(id).await
    }
}

#[tokio::test]
async fn a_context_update_does_not_undo_the_answer_stored_meanwhile() {
    let mut fx = fixture();
    let repo = Arc::new(HoldLoad {
        inner: Arc::clone(&fx.deps.agents),
        armed: AtomicBool::new(false),
        held: Notify::new(),
        release: Notify::new(),
    });
    fx.deps.agents = Arc::clone(&repo) as Arc<dyn AgentRepo>;
    let (_git, service, agent) =
        spawn_worker_prompted(&fx, PermissionMode::Manual, "need tool").await;
    let session = fx.connector.session(agent.id()).unwrap();
    let request = session
        .request_permission(PermissionPrompt {
            tool_title: "Bash".into(),
            description: "run ls".into(),
            options: allow_options(),
            mcp_server: None,
            paths: Vec::new(),
        })
        .await
        .unwrap();

    repo.armed.store(true, Ordering::SeqCst);
    let context = tokio::spawn(async move {
        let usage = AgentEventKind::ContextUsage {
            used_tokens: 10,
            window_tokens: 100,
        };
        session.emit(usage).await;
    });
    repo.held.notified().await;
    service
        .answer_permission(ProjectScope::Owner, request, "allow".into(), Answerer::User)
        .await
        .unwrap();
    repo.release.notify_one();
    context.await.unwrap();

    let stored = service.get(ProjectScope::Owner, agent.id()).await.unwrap();
    assert_eq!(stored.status(), &AgentStatus::Running);
    let usage = ContextUsage {
        used_tokens: 10,
        window_tokens: 100,
    };
    assert_eq!(stored.context_usage(), Some(usage));
}
