//! Agent lifecycle and timeline command handlers.

use super::{Handler, agent_ok, capped_limit, done, failure, mapped};
use crate::mapping;
use kas_app::ProjectScope;
use kas_domain::Answerer;
use kas_protocol::{AgentEvent, CommandOutput, NewAgent, Outcome, PermissionMode};

/// Largest page of timeline events, in bytes of JSON. The app reads on from the last event.
const PAGE_BYTES: usize = 2 * 1024 * 1024;

/// The first `events` that fit in `max` bytes, and always at least one, so a reader that pages
/// by the last event moves on.
fn event_page(events: impl Iterator<Item = AgentEvent>, max: usize) -> Vec<AgentEvent> {
    let mut page = Vec::new();
    let mut bytes = 0;
    for event in events {
        bytes += serde_json::to_string(&event).map_or(0, |json| json.len());
        if bytes > max && !page.is_empty() {
            break;
        }
        page.push(event);
    }
    page
}

impl Handler {
    pub(super) async fn list_agents(
        &self,
        project: kas_protocol::ProjectId,
        include_removed: bool,
    ) -> Outcome {
        self.with_project_id(project, |id| async move {
            let listed = if include_removed {
                self.agents.list_with_removed(id).await
            } else {
                self.agents.list(id).await
            };
            match listed {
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
        // The CLI refuses a short id such as `composer-2.5`; start it as the catalogue id.
        let model = match self.settings.canonical_model(&fields.model).await {
            Ok(model) => model,
            Err(err) => return failure(err),
        };
        match self
            .agents
            .spawn(
                project_id,
                fields.name,
                fields.role,
                fields.kind,
                model,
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

    pub(super) async fn remove_agent(
        &self,
        agent: kas_protocol::AgentId,
        confirm: bool,
    ) -> Outcome {
        self.with_agent_id(agent, |id| async move {
            let removal = self.agents.remove(ProjectScope::Owner, id, confirm).await;
            mapped(removal, |removal| CommandOutput::AgentRemoval {
                removal: mapping::agent_removal(&removal),
            })
        })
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
        self.agent_mutation(agent, |id| {
            self.agents.switch_model(
                &self.settings,
                ProjectScope::Owner,
                id,
                model,
                reasoning_effort,
            )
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
                        events: event_page(events.iter().map(mapping::agent_event), PAGE_BYTES),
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

#[cfg(test)]
mod tests {
    use super::event_page;
    use kas_protocol::{AgentEvent, AgentEventKind, AgentId, UnixMillis};

    fn events(count: u64, bytes: usize) -> impl Iterator<Item = AgentEvent> {
        (1..=count).map(move |seq| AgentEvent {
            agent_id: AgentId::new("agent".to_owned()),
            seq,
            at: UnixMillis(0),
            kind: AgentEventKind::AssistantText {
                text: "x".repeat(bytes),
            },
        })
    }

    fn seqs(page: &[AgentEvent]) -> Vec<u64> {
        page.iter().map(|event| event.seq).collect()
    }

    #[test]
    fn a_page_ends_before_it_grows_over_the_limit() {
        assert_eq!(seqs(&event_page(events(5, 1000), 3500)), [1, 2, 3]);
        assert_eq!(seqs(&event_page(events(5, 10), 3500)), [1, 2, 3, 4, 5]);
    }

    #[test]
    fn an_event_over_the_limit_still_makes_a_page() {
        assert_eq!(seqs(&event_page(events(3, 5000), 3500)), [1]);
    }
}
