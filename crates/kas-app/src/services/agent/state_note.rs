//! State block delivery: one system note after a resume or a live context compaction.

use super::delivery::AgentEventSink;
use super::{AgentService, load_agent, lock};
use crate::{AppResult, ContextService, Deps, MailboxService, ProjectScope};
use kas_domain::{AgentId, AgentStatus, MessageKind, Recipient, Sender};
use std::sync::Arc;

impl AgentService {
    /// Binds the context service that builds the state block after resume and compaction.
    pub fn bind_context(&self, context: Arc<ContextService>) {
        *lock(&self.context) = Some(context);
    }

    pub(super) fn context(&self) -> Option<Arc<ContextService>> {
        lock(&self.context).clone()
    }

    /// Posts the state block after a restart resumed `id`; failures are logged, never fatal.
    pub(super) async fn post_resume_state(&self, id: AgentId) {
        let Some(context) = self.context() else {
            return;
        };
        if let Err(err) = post_state_note(&self.deps, &self.mailbox, &context, id).await {
            tracing::warn!(agent_id = %id, %err, "state block after resume failed");
        }
    }
}

impl AgentEventSink {
    /// A live compaction finished. Posts the state block when the provider's signal is
    /// reliable and a turn is running; a compaction replayed while the session loads
    /// arrives before any turn and is covered by the resume block instead.
    pub(super) async fn on_compacted(&self) {
        let Some(context) = lock(&self.context).clone() else {
            return;
        };
        let Ok(agent) = load_agent(&self.deps, self.agent_id).await else {
            return;
        };
        let signalled = self
            .deps
            .connector
            .compaction_signal(&agent.model().provider);
        if !signalled || !matches!(agent.status(), AgentStatus::Running) {
            return;
        }
        if let Err(err) = post_state_note(&self.deps, &self.mailbox, &context, self.agent_id).await
        {
            tracing::warn!(agent_id = %self.agent_id, %err, "state block after compaction failed");
        }
    }
}

/// Sends the state block as a system note; the mailbox delivers it when the agent is idle.
async fn post_state_note(
    deps: &Deps,
    mailbox: &MailboxService,
    context: &ContextService,
    agent: AgentId,
) -> AppResult<()> {
    let body = context.state_block(agent).await?;
    if body.is_empty() {
        return Ok(());
    }
    let project = load_agent(deps, agent).await?.project_id();
    mailbox
        .send(
            ProjectScope::Project(project),
            project,
            Sender::System,
            Recipient::Agent { id: agent },
            MessageKind::Note,
            "Context state".to_owned(),
            body,
            None,
        )
        .await?;
    Ok(())
}
