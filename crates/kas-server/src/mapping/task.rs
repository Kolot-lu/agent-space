//! Task DTOs.

use super::time::unix_millis;
use kas_domain::{self as domain};
use kas_protocol::{
    self as wire, ResumeStatus, Task, TaskCancellation, TaskDecision, TaskEdit, TaskLink,
    TaskLinkKind, TaskSpec, TaskStatus,
};

/// Maps a domain task to the wire DTO.
#[must_use]
pub(crate) fn task(task: &domain::Task) -> Task {
    Task {
        id: wire::TaskId::new(task.id().to_string()),
        project_id: wire::ProjectId::new(task.project_id().to_string()),
        phase_id: task.phase_id().map(|id| wire::PhaseId::new(id.to_string())),
        title: task.title().as_str().to_owned(),
        spec: task_spec(task.spec()),
        role: task.role().as_str().to_owned(),
        status: task_status(task.status()),
        assignee: task.assignee().map(|id| wire::AgentId::new(id.to_string())),
        depends_on: task
            .depends_on()
            .iter()
            .map(|id| wire::TaskId::new(id.to_string()))
            .collect(),
        active_ms: u64::try_from(task.time_active().as_millis()).unwrap_or(u64::MAX),
        summary: task.summary().map(str::to_owned),
        edits: (!task.edits().is_empty()).then(|| task.edits().iter().map(task_edit).collect()),
        text_changed_after_hand_in: task.text_changed_after_hand_in().then_some(true),
        cancellation: task.cancellation().map(|cancellation| TaskCancellation {
            at: unix_millis(cancellation.at),
            by: super::message::sender(&cancellation.by),
            reason: cancellation.reason.clone(),
        }),
        links: (!task.links().is_empty()).then(|| {
            task.links()
                .iter()
                .map(|link| TaskLink {
                    kind: link_kind_wire(link.kind),
                    task: wire::TaskId::new(link.task.to_string()),
                })
                .collect()
        }),
        decisions: (!task.decisions().is_empty()).then(|| {
            task.decisions()
                .iter()
                .map(|decision| TaskDecision {
                    at: unix_millis(decision.at),
                    by: super::message::sender(&decision.by),
                    text: decision.text.clone(),
                })
                .collect()
        }),
    }
}

/// Maps the wire link kind to the domain one.
pub(crate) fn task_link_kind(kind: TaskLinkKind) -> domain::TaskLinkKind {
    match kind {
        TaskLinkKind::Needs => domain::TaskLinkKind::Needs,
        TaskLinkKind::With => domain::TaskLinkKind::With,
        TaskLinkKind::FollowUpOf => domain::TaskLinkKind::FollowUpOf,
    }
}

fn link_kind_wire(kind: domain::TaskLinkKind) -> TaskLinkKind {
    match kind {
        domain::TaskLinkKind::Needs => TaskLinkKind::Needs,
        domain::TaskLinkKind::With => TaskLinkKind::With,
        domain::TaskLinkKind::FollowUpOf => TaskLinkKind::FollowUpOf,
    }
}

fn task_edit(edit: &domain::TaskEdit) -> TaskEdit {
    TaskEdit {
        at: unix_millis(edit.at),
        by: super::message::sender(&edit.by),
        old_title: edit.old_title.clone(),
        old_description: edit.old_description.clone(),
        removed_decision: edit.removed_decision.clone(),
    }
}

fn task_spec(spec: &domain::TaskSpec) -> TaskSpec {
    TaskSpec {
        description: spec.description.clone(),
        steps: spec.steps.clone(),
        files: spec.files.clone(),
        acceptance: spec.acceptance.clone(),
    }
}

pub(crate) fn task_status(status: &domain::TaskStatus) -> TaskStatus {
    match status {
        domain::TaskStatus::Todo => TaskStatus::Todo,
        domain::TaskStatus::InProgress => TaskStatus::InProgress,
        domain::TaskStatus::Review => TaskStatus::Review,
        domain::TaskStatus::Done => TaskStatus::Done,
        domain::TaskStatus::Cancelled => TaskStatus::Cancelled,
        domain::TaskStatus::Blocked { resume_to } => TaskStatus::Blocked {
            resume_to: match resume_to {
                domain::ResumeStatus::Todo => ResumeStatus::Todo,
                domain::ResumeStatus::InProgress => ResumeStatus::InProgress,
                domain::ResumeStatus::Review => ResumeStatus::Review,
            },
        },
    }
}
