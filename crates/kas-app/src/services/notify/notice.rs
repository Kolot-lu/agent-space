//! The notice value and its kinds.

use kas_domain::{AgentId, ProjectId, QuestionId, TaskId};

/// What happened, as far as the user cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum NoticeKind {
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

impl NoticeKind {
    /// Every kind, in settings-screen order.
    pub const ALL: [Self; 7] = [
        Self::NeedsInput,
        Self::TaskFailed,
        Self::PhaseDone,
        Self::TaskDone,
        Self::PlanDone,
        Self::AutonomyStopped,
        Self::BudgetExceeded,
    ];

    /// Stable settings key suffix (`notify.events.<name>`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::NeedsInput => "needs_input",
            Self::TaskFailed => "task_failed",
            Self::PhaseDone => "phase_done",
            Self::PlanDone => "plan_done",
            Self::AutonomyStopped => "autonomy_stopped",
            Self::BudgetExceeded => "budget_exceeded",
            Self::TaskDone => "task_done",
        }
    }

    /// Parses [`Self::name`].
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// Default switch state when the user never touched it.
    #[must_use]
    pub const fn default_on(self) -> bool {
        !matches!(self, Self::TaskDone)
    }
}

/// One user-facing notice. Never carries prompts, code, paths or secret names or values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// Unique notice id.
    pub id: String,
    /// What happened.
    pub kind: NoticeKind,
    /// Project the item belongs to.
    pub project: ProjectId,
    /// Agent the item belongs to, when there is one.
    pub agent: Option<AgentId>,
    /// Task the item belongs to, when there is one.
    pub task: Option<TaskId>,
    /// Question to open, when the notice is about one.
    pub question: Option<QuestionId>,
    /// Short title, at most 120 characters.
    pub title: String,
    /// Short body, at most 120 characters.
    pub body: String,
}
