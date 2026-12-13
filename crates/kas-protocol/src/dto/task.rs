//! Task-related DTOs on the wire.

use crate::ids::{AgentId, PhaseId, ProjectId, TaskId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Structured task specification on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize, TS)]
pub struct TaskSpec {
    /// Free-form description.
    pub description: String,
    /// Ordered implementation steps.
    pub steps: Vec<String>,
    /// Files expected to change.
    pub files: Vec<String>,
    /// Acceptance criteria.
    pub acceptance: Vec<String>,
}

/// Status a blocked task returns to when unblocked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ResumeStatus {
    /// Return to todo.
    Todo,
    /// Return to in progress.
    InProgress,
    /// Return to review.
    Review,
}

/// Task workflow status on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TaskStatus {
    /// Not started.
    Todo,
    /// Actively being worked.
    InProgress,
    /// Awaiting review.
    Review,
    /// Completed.
    Done,
    /// Temporarily blocked.
    Blocked {
        /// Status to restore on unblock.
        resume_to: ResumeStatus,
    },
}

/// Task snapshot on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Task {
    /// Task id.
    pub id: TaskId,
    /// Owning project id.
    pub project_id: ProjectId,
    /// Optional phase id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub phase_id: Option<PhaseId>,
    /// Task title.
    pub title: String,
    /// Task specification.
    pub spec: TaskSpec,
    /// Role that should own the work.
    pub role: String,
    /// Current workflow status.
    pub status: TaskStatus,
    /// Assigned agent, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub assignee: Option<AgentId>,
    /// Upstream task dependencies.
    pub depends_on: Vec<TaskId>,
    /// Accumulated active work time in milliseconds.
    pub active_ms: u64,
    /// Optional completion summary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub summary: Option<String>,
}
