//! [`MessageDeliverer`] that posts command notices through [`MailboxService`].

use super::MailboxService;
use crate::ports::{AgentRepo, MessageDeliverer};
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{AgentId, MessageKind, Recipient, Sender};
use std::sync::Arc;

/// Posts notify bodies as system mailbox notes so delivery follows mailbox policy
/// (Idle → prompt now, Running → after turn, Paused/Stopped → hold).
pub struct MailboxNotifier {
    mailbox: Arc<MailboxService>,
    agents: Arc<dyn AgentRepo>,
}

impl MailboxNotifier {
    /// Builds a shared notifier over the process-wide mailbox and agent repo.
    #[must_use]
    pub fn new(mailbox: Arc<MailboxService>, agents: Arc<dyn AgentRepo>) -> Arc<Self> {
        Arc::new(Self { mailbox, agents })
    }
}

#[async_trait::async_trait]
impl MessageDeliverer for MailboxNotifier {
    async fn deliver_inbox_prompt(&self, agent: AgentId, body: String) -> AppResult<()> {
        let loaded = self.agents.get(agent).await?.ok_or(AppError::NotFound {
            entity: "agent",
            id: agent.to_string(),
        })?;
        let subject = notice_subject(&body);
        self.mailbox
            .send(
                ProjectScope::Project(loaded.project_id()),
                loaded.project_id(),
                Sender::System,
                Recipient::Agent { id: agent },
                MessageKind::Note,
                subject,
                body,
                None,
            )
            .await
            .map(|_| ())
    }

    async fn post_notice(&self, agent: AgentId, body: String, wake: bool) -> AppResult<()> {
        let loaded = self.agents.get(agent).await?.ok_or(AppError::NotFound {
            entity: "agent",
            id: agent.to_string(),
        })?;
        let subject = notice_subject(&body);
        self.mailbox
            .post_system_note(loaded.project_id(), agent, subject, body, wake)
            .await
    }
}

fn notice_subject(body: &str) -> String {
    let line = body.lines().next().unwrap_or("notice");
    let subject: String = line.chars().take(80).collect();
    if subject.trim().is_empty() {
        "notice".to_owned()
    } else {
        subject
    }
}
