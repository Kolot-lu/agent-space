//! Posts a Question so the user sees a new rule proposal in the project feed.

use super::RulesService;
use crate::AppResult;
use kas_domain::{
    AgentKind, MemoryRecordId, Message, MessageId, MessageKind, ProjectId, Recipient, Sender,
};

impl RulesService {
    pub(super) async fn post_proposal_question(
        &self,
        project: ProjectId,
        by: Sender,
        id: MemoryRecordId,
        title: &str,
    ) -> AppResult<()> {
        let Some(recipient) = self.user_inbox_agent(project).await? else {
            return Ok(());
        };
        let body = format!("Approve or reject the proposed rule: {title} ({id})");
        let message = Message::new(
            MessageId::from_uuid(self.deps.ids.next_uuid()),
            project,
            by,
            Recipient::Agent { id: recipient },
            MessageKind::Question,
            "Rule proposal".into(),
            body,
            None,
            self.deps.clock.now(),
        )?;
        self.deps.messages.save(&message).await?;
        self.deps
            .bus
            .publish(crate::AppEvent::MessageSaved { message });
        Ok(())
    }

    async fn user_inbox_agent(&self, project: ProjectId) -> AppResult<Option<kas_domain::AgentId>> {
        let agents = self.deps.agents.list_by_project(project).await?;
        if let Some(coord) = agents
            .iter()
            .find(|agent| agent.kind() == AgentKind::Coordinator)
        {
            return Ok(Some(coord.id()));
        }
        Ok(agents.first().map(kas_domain::Agent::id))
    }
}
