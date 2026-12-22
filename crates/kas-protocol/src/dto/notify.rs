//! Notification DTOs on the wire.

use crate::ids::{AgentId, ProjectId, QuestionId, TaskId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a notice is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum NoticeKindDto {
    /// A question, permission or secret request waits for the user.
    NeedsInput,
    /// A task ended badly.
    TaskFailed,
    /// An autonomy phase finished.
    PhaseDone,
    /// The whole plan finished.
    PlanDone,
    /// Autonomy stopped for a reason other than finishing.
    AutonomyStopped,
    /// A standing token budget was exceeded.
    BudgetExceeded,
    /// A task ended well.
    TaskDone,
}

/// One user-facing notice. Never carries prompts, code, paths or secrets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct NoticeDto {
    /// Unique notice id.
    pub id: String,
    /// What happened.
    pub kind: NoticeKindDto,
    /// Project the item belongs to.
    pub project: ProjectId,
    /// Agent the item belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub agent: Option<AgentId>,
    /// Task the item belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub task: Option<TaskId>,
    /// Question to open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub question: Option<QuestionId>,
    /// Short title (at most 120 characters).
    pub title: String,
    /// Short body (at most 120 characters).
    pub body: String,
}

/// One event switch of this daemon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct NotifyEventDto {
    /// Event kind.
    pub kind: NoticeKindDto,
    /// Whether it notifies.
    pub enabled: bool,
}
