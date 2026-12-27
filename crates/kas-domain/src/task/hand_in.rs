//! The commit a task handed in for review.

use crate::{AgentId, RepoId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// What one checkout held when its task was handed in: approve merges this commit, not the
/// agent's branch head.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandIn {
    /// Repository of the checkout.
    pub repo: RepoId,
    /// Agent that handed in.
    pub agent: AgentId,
    /// Branch the commit was on.
    pub branch: String,
    /// Full commit id.
    pub commit: String,
    /// When this commit was handed in.
    pub at: OffsetDateTime,
    /// When the task was first handed in by this agent; approvals go in this order.
    pub first_at: OffsetDateTime,
}

#[cfg(test)]
mod tests {
    use crate::{ProjectId, RoleName, Task, TaskId, TaskSpec, TaskTitle};

    #[test]
    fn a_task_stored_without_points_still_loads() {
        let task = Task::new(
            TaskId::from_uuid(uuid::Uuid::nil()),
            ProjectId::from_uuid(uuid::Uuid::nil()),
            TaskTitle::new("old").unwrap(),
            TaskSpec::default(),
            RoleName::new("core").unwrap(),
        );
        let stored = serde_json::to_value(&task).unwrap();
        assert!(stored.get("hand_ins").is_none());
        let loaded: Task = serde_json::from_value(stored).unwrap();
        assert_eq!(loaded.hand_ins(), []);
    }
}
