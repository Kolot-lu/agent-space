//! Task aggregate and task specification.

mod cancel;
mod current;
mod decision;
mod edit;
mod estimate;
mod hand_in;
mod links;
mod relation;
mod status;

pub use cancel::Cancellation;
pub use current::{ambiguous_tasks, current_task};
pub use decision::TaskDecision;
pub use edit::TaskEdit;
pub use estimate::{Estimate, TaskSize};
pub use hand_in::HandIn;
pub use relation::{TaskLink, TaskLinkKind, change_link};
pub use status::{ResumeStatus, TaskCommand, TaskStatus};

use crate::{
    AgentId, DomainError, PhaseId, PlanNodeId, ProjectId, RoleName, SourceRef, TaskId, TaskTitle,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use time::OffsetDateTime;

/// Structured specification attached to a task.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct TaskSpec {
    /// Free-form description of the work.
    pub description: String,
    /// Ordered implementation steps.
    pub steps: Vec<String>,
    /// Files expected to change.
    pub files: Vec<String>,
    /// Acceptance criteria.
    pub acceptance: Vec<String>,
}

/// A unit of work within a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    id: TaskId,
    project_id: ProjectId,
    phase_id: Option<PhaseId>,
    title: TaskTitle,
    spec: TaskSpec,
    role: RoleName,
    status: TaskStatus,
    assignee: Option<AgentId>,
    depends_on: Vec<TaskId>,
    time_active: Duration,
    summary: Option<String>,
    #[serde(default)]
    nodes: Vec<PlanNodeId>,
    #[serde(default)]
    estimate: Option<Estimate>,
    #[serde(default)]
    started_at: Option<OffsetDateTime>,
    #[serde(default)]
    finished_at: Option<OffsetDateTime>,
    #[serde(default)]
    import_source: Option<SourceRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    hand_ins: Vec<HandIn>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    edits: Vec<TaskEdit>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    text_changed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cancellation: Option<Cancellation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    decisions: Vec<TaskDecision>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    links: Vec<TaskLink>,
}

impl Task {
    /// Creates a task in [`TaskStatus::Todo`] with no phase, assignee or dependencies.
    #[must_use]
    pub fn new(
        id: TaskId,
        project_id: ProjectId,
        title: TaskTitle,
        spec: TaskSpec,
        role: RoleName,
    ) -> Self {
        Self {
            id,
            project_id,
            phase_id: None,
            title,
            spec,
            role,
            status: TaskStatus::Todo,
            assignee: None,
            depends_on: Vec::new(),
            time_active: Duration::ZERO,
            summary: None,
            nodes: Vec::new(),
            estimate: None,
            started_at: None,
            finished_at: None,
            import_source: None,
            hand_ins: Vec::new(),
            edits: Vec::new(),
            text_changed: false,
            cancellation: None,
            decisions: Vec::new(),
            links: Vec::new(),
        }
    }

    /// Creates a task for a plan import: the starting `status` comes from the imported plan
    /// (no worker run, no start/finish times) and `source` marks it as imported. Later status
    /// changes go through [`Task::apply`] like any other task.
    #[must_use]
    pub fn imported(
        id: TaskId,
        project_id: ProjectId,
        title: TaskTitle,
        spec: TaskSpec,
        role: RoleName,
        (source, status): (SourceRef, TaskStatus),
    ) -> Self {
        let mut task = Self::new(id, project_id, title, spec, role);
        task.status = status;
        task.import_source = Some(source);
        task
    }

    /// Task identifier.
    #[must_use]
    pub fn id(&self) -> TaskId {
        self.id
    }

    /// Owning project.
    #[must_use]
    pub fn project_id(&self) -> ProjectId {
        self.project_id
    }

    /// Optional phase.
    #[must_use]
    pub fn phase_id(&self) -> Option<PhaseId> {
        self.phase_id
    }

    /// Task title.
    #[must_use]
    pub fn title(&self) -> &TaskTitle {
        &self.title
    }

    /// Task specification.
    #[must_use]
    pub fn spec(&self) -> &TaskSpec {
        &self.spec
    }

    /// Role that should own the work.
    #[must_use]
    pub fn role(&self) -> &RoleName {
        &self.role
    }

    /// Current workflow status.
    #[must_use]
    pub fn status(&self) -> &TaskStatus {
        &self.status
    }

    /// Assigned agent, if any.
    #[must_use]
    pub fn assignee(&self) -> Option<AgentId> {
        self.assignee
    }

    /// Upstream task dependencies.
    #[must_use]
    pub fn depends_on(&self) -> &[TaskId] {
        &self.depends_on
    }

    /// Accumulated active work time.
    #[must_use]
    pub fn time_active(&self) -> Duration {
        self.time_active
    }

    /// Optional completion summary.
    #[must_use]
    pub fn summary(&self) -> Option<&str> {
        self.summary.as_deref()
    }

    /// Applies a workflow command; leaves status unchanged on error.
    ///
    /// # Errors
    /// Returns [`DomainError::InvalidTransition`] when the command is not allowed.
    pub fn apply(&mut self, command: TaskCommand) -> Result<(), DomainError> {
        self.status = self.status.transition(command)?;
        if command == TaskCommand::SubmitForReview {
            self.text_changed = false;
        }
        Ok(())
    }

    /// Commits handed in for review, one per writable checkout. Empty for tasks that were
    /// never handed in from a worktree.
    #[must_use]
    pub fn hand_ins(&self) -> &[HandIn] {
        &self.hand_ins
    }

    /// The commit handed in from `repo`.
    #[must_use]
    pub fn hand_in(&self, repo: crate::RepoId) -> Option<&HandIn> {
        self.hand_ins.iter().find(|item| item.repo == repo)
    }

    /// Replaces the handed-in commits.
    pub fn set_hand_ins(&mut self, hand_ins: Vec<HandIn>) {
        self.hand_ins = hand_ins;
        self.text_changed = false;
    }

    /// Sets or clears the phase.
    pub fn set_phase(&mut self, phase_id: Option<PhaseId>) {
        self.phase_id = phase_id;
    }

    /// Sets or clears the assignee.
    pub fn assign(&mut self, assignee: Option<AgentId>) {
        self.assignee = assignee;
    }

    /// Replaces dependencies, deduplicating while keeping first-seen order.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the task depends on itself.
    pub fn set_dependencies(&mut self, depends_on: Vec<TaskId>) -> Result<(), DomainError> {
        if depends_on.contains(&self.id) {
            return Err(DomainError::Invalid {
                field: "depends_on",
                reason: "task cannot depend on itself",
            });
        }
        self.depends_on = dedupe_keep_first(depends_on);
        Ok(())
    }

    /// Adds active time with saturating addition.
    pub fn add_active_time(&mut self, duration: Duration) {
        self.time_active = self.time_active.saturating_add(duration);
    }

    /// Sets or clears the summary.
    pub fn set_summary(&mut self, summary: Option<String>) {
        self.summary = summary;
    }
}

fn dedupe_keep_first<T: PartialEq>(items: Vec<T>) -> Vec<T> {
    let mut deduped = Vec::with_capacity(items.len());
    for item in items {
        if !deduped.contains(&item) {
            deduped.push(item);
        }
    }
    deduped
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn sample_task(id: TaskId) -> Task {
        Task::new(
            id,
            ProjectId::from_uuid(Uuid::nil()),
            TaskTitle::new("Do the thing").unwrap(),
            TaskSpec::default(),
            RoleName::new("core").unwrap(),
        )
    }

    #[test]
    fn dependency_dedupe_and_self_dependency() {
        let id = TaskId::from_uuid(Uuid::nil());
        let other_a = TaskId::from_uuid(Uuid::from_u128(1));
        let other_b = TaskId::from_uuid(Uuid::from_u128(2));
        let mut task = sample_task(id);
        task.set_dependencies(vec![other_a, other_b, other_a])
            .unwrap();
        assert_eq!(task.depends_on(), &[other_a, other_b]);
        let err = task.set_dependencies(vec![other_a, id]).unwrap_err();
        assert_eq!(
            err,
            DomainError::Invalid {
                field: "depends_on",
                reason: "task cannot depend on itself",
            }
        );
        assert_eq!(task.depends_on(), &[other_a, other_b]);
    }

    #[test]
    fn add_active_time_saturates() {
        let mut task = sample_task(TaskId::from_uuid(Uuid::nil()));
        task.add_active_time(Duration::from_secs(u64::MAX));
        task.add_active_time(Duration::from_secs(10));
        assert_eq!(task.time_active(), Duration::MAX);
    }
}
