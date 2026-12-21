#![allow(clippy::expect_used)]

use super::*;

fn mapped(event: AppEvent) -> Event {
    super::event(event).expect("wire event")
}
use kas_domain::{self as domain, AgentEvent as DomainAgentEvent, AgentId};
use kas_protocol::{AgentEventKind, Event};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::mapping::time::unix_millis;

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
    let wire = mapped(AppEvent::AccountUsageChanged { provider });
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
    let wire = mapped(AppEvent::MemoryChanged { project });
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
    let wire = mapped(AppEvent::MemoryIndexProgress {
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
    let wire = mapped(AppEvent::OverlapsChanged { project });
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
    let wire = mapped(AppEvent::SemanticSearchChanged {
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
    let wire = mapped(AppEvent::PlanChanged { project });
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
    let wire = mapped(AppEvent::RulesChanged { project });
    assert_eq!(
        wire,
        Event::RulesChanged {
            project_id: kas_protocol::ProjectId::new(project.to_string()),
        }
    );
}

#[test]
fn report_created_maps_to_wire() {
    let report = kas_domain::Report::new(
        kas_domain::NewReport {
            project: kas_domain::ProjectId::from_uuid(Uuid::from_u128(9)),
            agent: AgentId::from_uuid(Uuid::from_u128(8)),
            task: None,
            outcome: kas_domain::ReportOutcome::Failed,
            summary: "boom".into(),
            files_changed: Vec::new(),
            learnings: Vec::new(),
            blockers: None,
        },
        kas_domain::ReportId::from_uuid(Uuid::from_u128(7)),
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("report");
    let wire = mapped(AppEvent::ReportCreated {
        report: report.clone(),
    });
    match wire {
        Event::ReportCreated { report: dto } => {
            assert_eq!(dto.summary, "boom");
            assert_eq!(dto.id.as_str(), report.id().to_string());
        }
        other => panic!("expected ReportCreated, got {other:?}"),
    }
}

#[test]
fn storage_changed_maps_to_wire() {
    let project = kas_domain::ProjectId::from_uuid(Uuid::from_u128(9));
    let wire = mapped(AppEvent::StorageChanged { project });
    assert_eq!(
        wire,
        Event::StorageChanged {
            project_id: kas_protocol::ProjectId::new(project.to_string()),
        }
    );
}

#[test]
fn autonomy_changed_maps_to_wire() {
    let project = kas_domain::ProjectId::from_uuid(Uuid::from_u128(10));
    let wire = mapped(AppEvent::AutonomyChanged { project });
    assert_eq!(
        wire,
        Event::AutonomyChanged {
            project: kas_protocol::ProjectId::new(project.to_string()),
        }
    );
}

#[test]
fn question_changed_maps_to_wire() {
    let project = kas_domain::ProjectId::from_uuid(Uuid::from_u128(12));
    let question = kas_domain::QuestionId::from_uuid(Uuid::from_u128(13));
    let wire = mapped(AppEvent::QuestionChanged { project, question });
    assert_eq!(
        wire,
        Event::QuestionChanged {
            project: kas_protocol::ProjectId::new(project.to_string()),
            question: kas_protocol::QuestionId::new(question.to_string()),
        }
    );
}

#[test]
fn tooling_changed_maps_to_wire() {
    let project = kas_domain::ProjectId::from_uuid(Uuid::from_u128(14));
    let wire = mapped(AppEvent::ToolingChanged { project });
    assert_eq!(
        wire,
        Event::ToolingChanged {
            project: kas_protocol::ProjectId::new(project.to_string()),
        }
    );
}

#[test]
fn usage_budget_maps_to_wire() {
    let project = kas_domain::ProjectId::from_uuid(Uuid::from_u128(16));
    let budget = kas_domain::TokenBudget::new(
        kas_domain::BudgetId::from_uuid(Uuid::from_u128(17)),
        kas_domain::BudgetScope::Project(project),
        kas_domain::BudgetPeriod::Total,
        40,
    )
    .expect("budget");
    let status = kas_domain::BudgetStatus::new(budget, 50, OffsetDateTime::UNIX_EPOCH);
    let wire = mapped(AppEvent::UsageBudget { project, status });
    match wire {
        Event::UsageBudget {
            project: pid,
            status,
        } => {
            assert_eq!(pid.as_str(), project.to_string());
            assert_eq!(status.used, 50);
            assert_eq!(status.level, kas_protocol::BudgetLevelDto::Exceeded);
        }
        other => panic!("expected UsageBudget, got {other:?}"),
    }
}

#[test]
fn usage_changed_maps_to_wire() {
    let project = kas_domain::ProjectId::from_uuid(Uuid::from_u128(15));
    let wire = mapped(AppEvent::UsageChanged { project });
    assert_eq!(
        wire,
        Event::UsageChanged {
            project: kas_protocol::ProjectId::new(project.to_string()),
        }
    );
}

#[test]
fn secret_used_maps_to_wire() {
    let project = kas_domain::ProjectId::from_uuid(Uuid::from_u128(11));
    let secret = kas_domain::SecretId::from_uuid(Uuid::from_u128(12));
    let wire = mapped(AppEvent::SecretUsed { project, secret });
    assert_eq!(
        wire,
        Event::SecretUsed {
            project: kas_protocol::ProjectId::new(project.to_string()),
        }
    );
    let json = serde_json::to_string(&wire).expect("json");
    assert!(!json.contains("fake"), "{json}");
}

#[test]
fn secrets_changed_maps_to_wire() {
    let project = kas_domain::ProjectId::from_uuid(Uuid::from_u128(11));
    let wire = mapped(AppEvent::SecretsChanged { project });
    assert_eq!(
        wire,
        Event::SecretsChanged {
            project_id: kas_protocol::ProjectId::new(project.to_string()),
        }
    );
}
