//! Agent lifecycle and timeline command handlers.

use super::{Handler, agent_ok, capped_limit, done, failure};
use crate::mapping;
use kas_app::ProjectScope;
use kas_domain::Answerer;
use kas_protocol::{CommandOutput, NewAgent, Outcome, PermissionMode};

impl Handler {
    pub(super) async fn list_agents(&self, project: kas_protocol::ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.agents.list(id).await {
                Ok(agents) => Outcome::Success {
                    output: CommandOutput::Agents {
                        agents: agents.iter().map(mapping::agent).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn spawn_agent(
        &self,
        project: kas_protocol::ProjectId,
        agent: NewAgent,
    ) -> Outcome {
        let project_id = match mapping::parse_project_id(&project) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        if let Err(err) = self.projects.get(project_id).await {
            return failure(err);
        }
        let fields = match mapping::spawn_fields(&agent) {
            Ok(fields) => fields,
            Err(error) => return Outcome::Failure { error },
        };
        match self
            .agents
            .spawn(
                project_id,
                fields.name,
                fields.role,
                fields.kind,
                fields.model,
                fields.permission_mode,
            )
            .await
        {
            Ok(spawned) => {
                if let Err(err) = self
                    .settings
                    .record_last_used(project_id, spawned.model().clone())
                    .await
                {
                    tracing::warn!(error = %err, "failed to record last used model after spawn");
                }
                agent_ok(&spawned)
            }
            Err(err) => failure(err),
        }
    }

    pub(super) async fn send_input(
        &self,
        agent: kas_protocol::AgentId,
        text: String,
        attachments: Vec<kas_protocol::AttachmentId>,
    ) -> Outcome {
        self.with_agent_id(agent, |id| async move {
            let mut parsed = Vec::with_capacity(attachments.len());
            for attachment in &attachments {
                match mapping::parse_attachment_id(attachment) {
                    Ok(id) => parsed.push(id),
                    Err(error) => return Outcome::Failure { error },
                }
            }
            super::prompt_queue::delivery_outcome(
                self.agents
                    .send_user_input(ProjectScope::Owner, id, text, parsed)
                    .await,
            )
        })
        .await
    }

    pub(super) async fn pause_agent(&self, agent: kas_protocol::AgentId) -> Outcome {
        self.agent_mutation(agent, |id| self.agents.pause(ProjectScope::Owner, id))
            .await
    }

    pub(super) async fn resume_agent(&self, agent: kas_protocol::AgentId) -> Outcome {
        self.agent_mutation(agent, |id| self.agents.resume(ProjectScope::Owner, id))
            .await
    }

    pub(super) async fn stop_agent(&self, agent: kas_protocol::AgentId) -> Outcome {
        self.agent_mutation(agent, |id| self.agents.stop(ProjectScope::Owner, id))
            .await
    }

    pub(super) async fn set_permission_mode(
        &self,
        agent: kas_protocol::AgentId,
        mode: PermissionMode,
    ) -> Outcome {
        let domain_mode = mapping::permission_mode_in(mode);
        self.agent_mutation(agent, |id| {
            self.agents
                .set_permission_mode(ProjectScope::Owner, id, domain_mode)
        })
        .await
    }

    pub(super) async fn set_agent_model(
        &self,
        agent: kas_protocol::AgentId,
        model: String,
        reasoning_effort: Option<String>,
    ) -> Outcome {
        self.agent_mutation(agent, |id| async move {
            let current = self.agents.get(ProjectScope::Owner, id).await?;
            let choice = kas_domain::ModelChoice {
                provider: current.model().provider.clone(),
                model: kas_domain::ModelId::new(model)?,
                reasoning_effort: reasoning_effort
                    .map(kas_domain::ReasoningEffort::new)
                    .transpose()?,
            };
            let choice = self.settings.canonical_model(&choice).await?;
            self.agents.set_model(ProjectScope::Owner, id, choice).await
        })
        .await
    }

    pub(super) async fn answer_permission(
        &self,
        request: kas_protocol::PermissionRequestId,
        option_id: String,
    ) -> Outcome {
        let id = match mapping::parse_permission_request_id(&request) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        match self
            .agents
            .answer_permission(ProjectScope::Owner, id, option_id, Answerer::User)
            .await
        {
            Ok(_) => done(),
            Err(err) => failure(err),
        }
    }

    pub(super) async fn tail_events(
        &self,
        agent: kas_protocol::AgentId,
        after_seq: u64,
        limit: u32,
    ) -> Outcome {
        let capped = capped_limit(limit);
        self.with_agent_id(agent, |id| async move {
            match self.agents.tail_events(id, after_seq, capped).await {
                Ok(events) => Outcome::Success {
                    output: CommandOutput::AgentEvents {
                        events: events.iter().map(mapping::agent_event).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn list_pending_permissions(
        &self,
        project: kas_protocol::ProjectId,
    ) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.agents.list_pending_permissions(id).await {
                Ok(requests) => Outcome::Success {
                    output: CommandOutput::Permissions {
                        requests: requests.iter().map(mapping::permission_request).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }
}
