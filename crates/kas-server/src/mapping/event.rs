//! Push events and agent timeline DTOs.

use kas_app::AppEvent;
use kas_domain::{self as domain};
use kas_protocol::{
    self as wire, AgentEvent, AgentEventKind, Event, PlanEntry, PlanEntryStatus, StopReason,
    ToolCallStatus, ToolKind,
};

use super::agent::{agent, token_usage};
use super::command::{command_limits, command_run, system_load};
use super::message::message;
use super::permission::permission_request;
use super::project::project;
use super::task::task;
use super::time::unix_millis;

/// Maps an application event onto a wire push event.
#[must_use]
pub(crate) fn event(event: AppEvent) -> Event {
    match event {
        AppEvent::ProjectSaved { project: p } => Event::ProjectSaved {
            project: project(&p),
        },
        AppEvent::ProjectDeleted { id } => Event::ProjectDeleted {
            id: wire::ProjectId::new(id.to_string()),
        },
        AppEvent::ProjectIdentityChangedByCoordinator { project: p } => {
            Event::ProjectIdentityChangedByCoordinator {
                project: project(&p),
            }
        }
        AppEvent::AgentSaved { agent: a } => Event::AgentSaved { agent: agent(&a) },
        AppEvent::AgentDeleted { id } => Event::AgentDeleted {
            id: wire::AgentId::new(id.to_string()),
        },
        AppEvent::AgentEventAppended { event: e } => Event::AgentEventAppended {
            event: agent_event(&e),
        },
        AppEvent::TaskSaved { task: t } => Event::TaskSaved { task: task(&t) },
        AppEvent::TaskDeleted { id } => Event::TaskDeleted {
            id: wire::TaskId::new(id.to_string()),
        },
        AppEvent::MessageSaved { message: m } => Event::MessageSaved {
            message: message(&m),
        },
        AppEvent::PermissionSaved { request: r } => Event::PermissionSaved {
            request: permission_request(&r),
        },
        AppEvent::ProviderStateChanged { status } => Event::ProviderStateChanged {
            status: super::provider_setup_status(&status),
        },
        AppEvent::ProviderInstallProgress { provider, progress } => {
            Event::ProviderInstallProgress {
                provider: provider.as_str().to_owned(),
                progress: super::install_progress(&progress),
            }
        }
        AppEvent::ProviderModelsChanged { provider } => Event::ProviderModelsChanged {
            provider: provider.as_str().to_owned(),
        },
        AppEvent::AccountUsageChanged { provider } => Event::AccountUsageChanged {
            provider: provider.as_str().to_owned(),
        },
        AppEvent::ModelSettingsChanged { project } => Event::ModelSettingsChanged {
            project: project.map(|id| wire::ProjectId::new(id.to_string())),
        },
        AppEvent::CommandSaved { run } => Event::CommandSaved {
            run: command_run(&run),
        },
        AppEvent::SystemLoadSampled {
            load,
            running_heavy,
            limits,
        } => Event::SystemLoad {
            load: system_load(&load),
            running_heavy,
            limits: command_limits(&limits),
        },
        AppEvent::MemoryChanged { project } => Event::MemoryChanged {
            project: wire::ProjectId::new(project.to_string()),
        },
        AppEvent::MemoryIndexProgress {
            project,
            embedded,
            total,
        } => Event::MemoryIndexProgress {
            project: wire::ProjectId::new(project.to_string()),
            embedded,
            total,
        },
        AppEvent::ResourcesChanged { view } => Event::ResourcesChanged {
            view: super::resource_view(&view),
        },
        AppEvent::SemanticSearchChanged { status } => Event::SemanticSearchChanged {
            status: super::semantic_search_status(&status),
        },
        AppEvent::StorageChanged { project } => Event::StorageChanged {
            project_id: wire::ProjectId::new(project.to_string()),
        },
        AppEvent::OverlapsChanged { project } => Event::OverlapsChanged {
            project_id: wire::ProjectId::new(project.to_string()),
        },
        AppEvent::PlanChanged { project } => Event::PlanChanged {
            project: wire::ProjectId::new(project.to_string()),
        },
        AppEvent::RulesChanged { project } => Event::RulesChanged {
            project_id: wire::ProjectId::new(project.to_string()),
        },
    }
}

/// Maps a domain agent timeline event to the wire DTO.
#[must_use]
pub(crate) fn agent_event(event: &domain::AgentEvent) -> AgentEvent {
    AgentEvent {
        agent_id: wire::AgentId::new(event.agent_id.to_string()),
        seq: event.seq,
        at: unix_millis(event.at),
        kind: agent_event_kind(&event.kind),
    }
}

fn agent_event_kind(kind: &domain::AgentEventKind) -> AgentEventKind {
    match kind {
        domain::AgentEventKind::Started => AgentEventKind::Started,
        domain::AgentEventKind::UserMessage { text, attachments } => AgentEventKind::UserMessage {
            text: text.clone(),
            attachments: attachments
                .iter()
                .copied()
                .map(super::ids::attachment_id_out)
                .collect(),
        },
        domain::AgentEventKind::AssistantText { text } => {
            AgentEventKind::AssistantText { text: text.clone() }
        }
        domain::AgentEventKind::Thought { text } => AgentEventKind::Thought { text: text.clone() },
        domain::AgentEventKind::ToolCall {
            call_id,
            title,
            tool_kind,
        } => AgentEventKind::ToolCall {
            call_id: call_id.clone(),
            title: title.clone(),
            tool_kind: tool_kind_wire(*tool_kind),
        },
        domain::AgentEventKind::ToolResult {
            call_id,
            status,
            output,
        } => AgentEventKind::ToolResult {
            call_id: call_id.clone(),
            status: tool_call_status(*status),
            output: output.clone(),
        },
        domain::AgentEventKind::Plan { entries } => AgentEventKind::Plan {
            entries: entries
                .iter()
                .map(|entry| PlanEntry {
                    content: entry.content.clone(),
                    status: match entry.status {
                        domain::PlanEntryStatus::Pending => PlanEntryStatus::Pending,
                        domain::PlanEntryStatus::InProgress => PlanEntryStatus::InProgress,
                        domain::PlanEntryStatus::Completed => PlanEntryStatus::Completed,
                    },
                })
                .collect(),
        },
        domain::AgentEventKind::PermissionRequested { request_id } => {
            AgentEventKind::PermissionRequested {
                request_id: wire::PermissionRequestId::new(request_id.to_string()),
            }
        }
        domain::AgentEventKind::Usage { usage } => AgentEventKind::Usage {
            usage: token_usage(*usage),
        },
        domain::AgentEventKind::TurnFinished { stop_reason } => AgentEventKind::TurnFinished {
            stop_reason: match stop_reason {
                domain::StopReason::EndTurn => StopReason::EndTurn,
                domain::StopReason::MaxTokens => StopReason::MaxTokens,
                domain::StopReason::MaxTurnRequests => StopReason::MaxTurnRequests,
                domain::StopReason::Refusal => StopReason::Refusal,
                domain::StopReason::Cancelled => StopReason::Cancelled,
            },
        },
        domain::AgentEventKind::Error { message } => AgentEventKind::Error {
            message: message.clone(),
        },
        domain::AgentEventKind::LimitHit {
            kind,
            resets_at,
            message,
        } => AgentEventKind::LimitHit {
            kind: kind.name().to_owned(),
            resets_at: resets_at.map(unix_millis),
            message: message.clone(),
        },
        domain::AgentEventKind::Exited { exit_code } => AgentEventKind::Exited {
            exit_code: *exit_code,
        },
    }
}

fn tool_kind_wire(kind: domain::ToolKind) -> ToolKind {
    match kind {
        domain::ToolKind::Read => ToolKind::Read,
        domain::ToolKind::Edit => ToolKind::Edit,
        domain::ToolKind::Delete => ToolKind::Delete,
        domain::ToolKind::Move => ToolKind::Move,
        domain::ToolKind::Search => ToolKind::Search,
        domain::ToolKind::Execute => ToolKind::Execute,
        domain::ToolKind::Think => ToolKind::Think,
        domain::ToolKind::Fetch => ToolKind::Fetch,
        domain::ToolKind::Other => ToolKind::Other,
    }
}

fn tool_call_status(status: domain::ToolCallStatus) -> ToolCallStatus {
    match status {
        domain::ToolCallStatus::Pending => ToolCallStatus::Pending,
        domain::ToolCallStatus::InProgress => ToolCallStatus::InProgress,
        domain::ToolCallStatus::Completed => ToolCallStatus::Completed,
        domain::ToolCallStatus::Failed => ToolCallStatus::Failed,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;
    use kas_domain::{AgentEvent as DomainAgentEvent, AgentId};
    use time::OffsetDateTime;
    use uuid::Uuid;

    #[test]
    fn user_message_maps_to_wire() {
        let domain = DomainAgentEvent {
            agent_id: AgentId::from_uuid(Uuid::from_u128(1)),
            seq: 3,
            at: OffsetDateTime::UNIX_EPOCH,
            kind: domain::AgentEventKind::UserMessage {
                text: "hello from me".into(),
                attachments: Vec::new(),
            },
        };
        let wire = agent_event(&domain);
        assert_eq!(wire.seq, 3);
        match wire.kind {
            AgentEventKind::UserMessage { text, attachments } => {
                assert_eq!(text, "hello from me");
                assert_eq!(attachments, [] as [kas_protocol::AttachmentId; 0]);
            }
            other => panic!("expected UserMessage, got {other:?}"),
        }
    }

    #[test]
    fn limit_hit_maps_to_wire() {
        let domain = DomainAgentEvent {
            agent_id: AgentId::from_uuid(Uuid::from_u128(2)),
            seq: 4,
            at: OffsetDateTime::UNIX_EPOCH,
            kind: domain::AgentEventKind::LimitHit {
                kind: domain::LimitKind::Weekly,
                resets_at: Some(OffsetDateTime::UNIX_EPOCH),
                message: "weekly limit reached".into(),
            },
        };
        let wire = agent_event(&domain);
        match wire.kind {
            AgentEventKind::LimitHit {
                kind,
                resets_at,
                message,
            } => {
                assert_eq!(kind, "weekly");
                assert_eq!(resets_at, Some(unix_millis(OffsetDateTime::UNIX_EPOCH)));
                assert_eq!(message, "weekly limit reached");
            }
            other => panic!("expected LimitHit, got {other:?}"),
        }
    }

    #[test]
    fn account_usage_changed_maps_to_wire() {
        let provider = kas_domain::ProviderId::new("claude").expect("provider");
        let wire = event(AppEvent::AccountUsageChanged { provider });
        assert_eq!(
            wire,
            Event::AccountUsageChanged {
                provider: "claude".into()
            }
        );
    }

    #[test]
    fn memory_changed_maps_to_wire() {
        let project = kas_domain::ProjectId::from_uuid(Uuid::from_u128(9));
        let wire = event(AppEvent::MemoryChanged { project });
        assert_eq!(
            wire,
            Event::MemoryChanged {
                project: kas_protocol::ProjectId::new(project.to_string()),
            }
        );
    }

    #[test]
    fn memory_index_progress_maps_to_wire() {
        let project = kas_domain::ProjectId::from_uuid(Uuid::from_u128(9));
        let wire = event(AppEvent::MemoryIndexProgress {
            project,
            embedded: 3,
            total: 10,
        });
        assert_eq!(
            wire,
            Event::MemoryIndexProgress {
                project: kas_protocol::ProjectId::new(project.to_string()),
                embedded: 3,
                total: 10,
            }
        );
    }

    #[test]
    fn overlaps_changed_maps_to_wire() {
        let project = kas_domain::ProjectId::from_uuid(Uuid::from_u128(9));
        let wire = event(AppEvent::OverlapsChanged { project });
        assert_eq!(
            wire,
            Event::OverlapsChanged {
                project_id: kas_protocol::ProjectId::new(project.to_string()),
            }
        );
    }

    #[test]
    fn semantic_search_changed_maps_to_wire() {
        let status = kas_app::SemanticSearchStatus {
            enabled: false,
            embedder: kas_app::ports::EmbedderStatus::Disabled,
            model: kas_app::SemanticModelInfo {
                name: "EmbeddingGemma 300M".into(),
                download_bytes: 10,
                location: std::env::temp_dir()
                    .join("kas-models")
                    .to_string_lossy()
                    .into_owned(),
                disk_free_bytes: 4,
            },
        };
        let wire = event(AppEvent::SemanticSearchChanged {
            status: status.clone(),
        });
        match wire {
            Event::SemanticSearchChanged { status: mapped } => {
                assert!(!mapped.enabled);
                assert_eq!(mapped.model.download_bytes, 10);
            }
            other => panic!("expected SemanticSearchChanged, got {other:?}"),
        }
    }

    #[test]
    fn plan_changed_maps_to_wire() {
        let project = kas_domain::ProjectId::from_uuid(Uuid::from_u128(9));
        let wire = event(AppEvent::PlanChanged { project });
        assert_eq!(
            wire,
            Event::PlanChanged {
                project: kas_protocol::ProjectId::new(project.to_string()),
            }
        );
    }

    #[test]
    fn rules_changed_maps_to_wire() {
        let project = kas_domain::ProjectId::from_uuid(Uuid::from_u128(9));
        let wire = event(AppEvent::RulesChanged { project });
        assert_eq!(
            wire,
            Event::RulesChanged {
                project_id: kas_protocol::ProjectId::new(project.to_string()),
            }
        );
    }

    #[test]
    fn storage_changed_maps_to_wire() {
        let project = kas_domain::ProjectId::from_uuid(Uuid::from_u128(9));
        let wire = event(AppEvent::StorageChanged { project });
        assert_eq!(
            wire,
            Event::StorageChanged {
                project_id: kas_protocol::ProjectId::new(project.to_string()),
            }
        );
    }
}
