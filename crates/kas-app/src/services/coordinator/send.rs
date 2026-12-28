//! Route user text to a live coordinator and spawn a new one when needed.

use super::CoordinatorService;
use super::prompts::first_prompt;
use crate::ports::PromptDelivery;
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{
    Agent, AgentKind, AgentName, AgentStatus, MessageKind, PermissionMode, ProjectId, Recipient,
    RoleName, Sender,
};

impl CoordinatorService {
    pub(super) async fn route_to_live(
        &self,
        agent: Agent,
        text: String,
    ) -> AppResult<PromptDelivery> {
        let scope = ProjectScope::Project(agent.project_id());
        if matches!(
            agent.status(),
            AgentStatus::Created
                | AgentStatus::Starting
                | AgentStatus::Idle
                | AgentStatus::Asleep
                | AgentStatus::Running
                | AgentStatus::WaitingPermission
                | AgentStatus::Paused
        ) {
            return self
                .agents
                .send_user_input(scope, agent.id(), text, Vec::new())
                .await;
        }
        // Waiting for a limit, …: the mailbox holds it until the coordinator can work.
        self.agents.record_user_message(agent.id(), &text).await?;
        self.mailbox
            .send(
                scope,
                agent.project_id(),
                Sender::User,
                Recipient::Agent { id: agent.id() },
                MessageKind::Note,
                "message from the user".to_owned(),
                text,
                None,
            )
            .await?;
        Ok(PromptDelivery::Sent)
    }

    pub(super) async fn spawn_new(
        &self,
        project: ProjectId,
        initial_mode: PermissionMode,
        first_message: Option<&str>,
    ) -> AppResult<Agent> {
        let project_entity =
            self.deps
                .projects
                .get(project)
                .await?
                .ok_or_else(|| AppError::NotFound {
                    entity: "project",
                    id: project.to_string(),
                })?;
        let role = RoleName::new("coordinator")?;
        let name = AgentName::new("coordinator")?;
        let model = self.settings.resolve(true, project, &role, None);
        if !self.deps.connector.supports_mcp(&model.provider) {
            return Err(AppError::Validation(format!(
                "provider `{}` cannot run the coordinator: no MCP support",
                model.provider
            )));
        }
        // Reserved: the bootstrap must be this coordinator's first turn. A note that reaches
        // the mailbox meanwhile (automatic onboarding finishing in the background) waits for
        // that turn instead of prompting the idle session first and making this prompt fail.
        let agent = self
            .agents
            .spawn_reserved(
                project,
                name,
                role,
                AgentKind::Coordinator,
                model,
                initial_mode,
            )
            .await?;
        if let Some(message) = first_message {
            self.agents.record_user_message(agent.id(), message).await?;
        }
        let onboarding = crate::services::lock(&self.onboarding).clone();
        let note = match onboarding {
            Some(onboarding) => onboarding.latest_note(project).await,
            None => None,
        };
        let prompt = first_prompt(&project_entity, note.as_deref(), first_message);
        self.agents
            .send_input(ProjectScope::Project(project), agent.id(), prompt)
            .await?;
        self.agents
            .get(ProjectScope::Project(project), agent.id())
            .await
    }
}
