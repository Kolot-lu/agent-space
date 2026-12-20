//! Coordinator note after approve or send-back.

use super::service::ReviewService;
use kas_domain::{AgentKind, MessageKind, ProjectId, Recipient, Sender};

impl ReviewService {
    pub(super) async fn notify_coordinator(&self, project: ProjectId, body: String) {
        let coordinators = match self.deps.agents.list_by_project(project).await {
            Ok(agents) => agents,
            Err(err) => {
                tracing::warn!(%err, "review coordinator lookup failed");
                return;
            }
        };
        let Some(coordinator) = coordinators
            .into_iter()
            .find(|agent| agent.kind() == AgentKind::Coordinator)
        else {
            return;
        };
        let subject: String = body.chars().take(80).collect();
        if let Err(err) = self
            .mailbox
            .send(
                crate::ProjectScope::Project(project),
                project,
                Sender::System,
                Recipient::Agent {
                    id: coordinator.id(),
                },
                MessageKind::Note,
                subject,
                body,
                None,
            )
            .await
        {
            tracing::warn!(%err, "review coordinator note failed");
        }
    }
}
