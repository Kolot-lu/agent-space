//! Task DTOs.

use kas_domain::{self as domain};
use kas_protocol::{self as wire, ResumeStatus, Task, TaskSpec, TaskStatus};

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
        domain::TaskStatus::Blocked { resume_to } => TaskStatus::Blocked {
            resume_to: match resume_to {
                domain::ResumeStatus::Todo => ResumeStatus::Todo,
                domain::ResumeStatus::InProgress => ResumeStatus::InProgress,
                domain::ResumeStatus::Review => ResumeStatus::Review,
            },
        },
    }
}
