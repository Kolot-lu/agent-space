//! Notification DTOs.

use kas_app::{Notice, NoticeKind};
use kas_protocol::{
    AgentId, NoticeDto, NoticeKindDto, NotifyEventDto, ProjectId, QuestionId, TaskId,
};

/// Maps an application notice kind to the wire kind.
#[must_use]
pub(crate) fn notice_kind(kind: NoticeKind) -> NoticeKindDto {
    match kind {
        NoticeKind::NeedsInput => NoticeKindDto::NeedsInput,
        NoticeKind::TaskFailed => NoticeKindDto::TaskFailed,
        NoticeKind::PhaseDone => NoticeKindDto::PhaseDone,
        NoticeKind::PlanDone => NoticeKindDto::PlanDone,
        NoticeKind::AutonomyStopped => NoticeKindDto::AutonomyStopped,
        NoticeKind::BudgetExceeded => NoticeKindDto::BudgetExceeded,
        NoticeKind::TaskDone => NoticeKindDto::TaskDone,
    }
}

/// Maps a wire kind back to the application kind.
#[must_use]
pub(crate) fn notice_kind_from_wire(kind: NoticeKindDto) -> NoticeKind {
    match kind {
        NoticeKindDto::NeedsInput => NoticeKind::NeedsInput,
        NoticeKindDto::TaskFailed => NoticeKind::TaskFailed,
        NoticeKindDto::PhaseDone => NoticeKind::PhaseDone,
        NoticeKindDto::PlanDone => NoticeKind::PlanDone,
        NoticeKindDto::AutonomyStopped => NoticeKind::AutonomyStopped,
        NoticeKindDto::BudgetExceeded => NoticeKind::BudgetExceeded,
        NoticeKindDto::TaskDone => NoticeKind::TaskDone,
    }
}

/// Maps a notice to the wire DTO.
#[must_use]
pub(crate) fn notice(item: &Notice) -> NoticeDto {
    NoticeDto {
        id: item.id.clone(),
        kind: notice_kind(item.kind),
        project: ProjectId::new(item.project.to_string()),
        agent: item.agent.map(|id| AgentId::new(id.to_string())),
        task: item.task.map(|id| TaskId::new(id.to_string())),
        question: item.question.map(|id| QuestionId::new(id.to_string())),
        title: item.title.clone(),
        body: item.body.clone(),
    }
}

/// Maps the switches to wire entries.
#[must_use]
pub(crate) fn notify_events(switches: &[(NoticeKind, bool)]) -> Vec<NotifyEventDto> {
    switches
        .iter()
        .map(|(kind, enabled)| NotifyEventDto {
            kind: notice_kind(*kind),
            enabled: *enabled,
        })
        .collect()
}
