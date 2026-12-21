//! Reviewer policy and task-review records on the wire.

use crate::dto::ModelChoice;
use crate::ids::{AgentId, ProjectId, ReviewId, TaskId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Per-project reviewer settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReviewerPolicyDto {
    /// Whether the reviewer runs on completed tasks.
    pub enabled: bool,
    /// Chosen reviewer model; omitted means suggestion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub choice: Option<ModelChoice>,
}

/// Reviewer verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReviewVerdictDto {
    /// The reviewer would approve.
    Approve,
    /// The reviewer would send the work back.
    RequestChanges,
}

/// Finding severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FindingSeverityDto {
    /// Blocks merge.
    Blocker,
    /// Serious issue.
    Major,
    /// Smaller issue.
    Minor,
    /// Style note.
    Nit,
}

/// One finding from a reviewer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReviewFindingDto {
    /// Finding severity.
    pub severity: FindingSeverityDto,
    /// Optional file path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub file: Option<String>,
    /// Optional line number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub line: Option<u32>,
    /// Finding text.
    pub text: String,
}

/// Lifecycle of one review record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReviewStateDto {
    /// Queued.
    Pending,
    /// The named reviewer is working.
    Running {
        /// Reviewer agent.
        reviewer: AgentId,
    },
    /// The reviewer submitted a verdict.
    Done {
        /// Submitted verdict.
        verdict: ReviewVerdictDto,
    },
    /// Cancelled.
    Cancelled,
}

/// One stored task review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TaskReviewRecordDto {
    /// Review id.
    pub id: ReviewId,
    /// Owning project.
    pub project: ProjectId,
    /// Reviewed task.
    pub task: TaskId,
    /// Worker that completed the task.
    pub author: AgentId,
    /// Current state.
    pub state: ReviewStateDto,
    /// Submitted summary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub summary: Option<String>,
    /// Submitted findings.
    pub findings: Vec<ReviewFindingDto>,
    /// When the review was requested.
    pub requested_at: UnixMillis,
    /// When the review finished or was cancelled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub finished_at: Option<UnixMillis>,
}
