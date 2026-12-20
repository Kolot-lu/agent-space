//! Work reports and project-feed lines on the wire.

use crate::ids::{AgentId, FeedEntryId, ProjectId, QuestionId, ReportId, TaskId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How a unit of work ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReportOutcome {
    /// Worker completed the task without blockers.
    Completed,
    /// Worker completed the task with blockers.
    Blocked,
    /// The agent failed while it had an assigned task.
    Failed,
    /// The agent process exited unexpectedly while it had an assigned task.
    Crashed,
}

/// Stored work report on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReportDto {
    /// Report id.
    pub id: ReportId,
    /// Owning project.
    pub project: ProjectId,
    /// Agent the report is about.
    pub agent: AgentId,
    /// Assigned task, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub task: Option<TaskId>,
    /// How the work ended.
    pub outcome: ReportOutcome,
    /// Summary or error text.
    pub summary: String,
    /// Files listed as changed.
    pub files_changed: Vec<String>,
    /// Learnings captured with the report.
    pub learnings: Vec<String>,
    /// Blocker text when the outcome is blocked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub blockers: Option<String>,
    /// Creation time as Unix milliseconds.
    pub created_at: UnixMillis,
}

/// Kind of a project-feed line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FeedKind {
    /// A report was created.
    Report {
        /// Report this feed line refers to.
        report: ReportId,
    },
    /// Coordinator status line.
    Status,
    /// Autonomy stopped, paused or resumed.
    Autonomy,
    /// A question was escalated to the user.
    Question {
        /// Question this feed line refers to.
        question: QuestionId,
    },
}

/// Stored project-feed line on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FeedEntryDto {
    /// Feed entry id.
    pub id: FeedEntryId,
    /// Owning project.
    pub project: ProjectId,
    /// When the entry was appended, as Unix milliseconds.
    pub at: UnixMillis,
    /// Kind of feed line.
    pub kind: FeedKind,
    /// Author agent, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub author: Option<AgentId>,
    /// One-line feed text.
    pub text: String,
}
