//! Giving a task up, and taking that back.

use super::{Task, TaskCommand};
use crate::{DomainError, Sender};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Characters a cancellation reason may have.
const REASON_MAX: usize = 500;

/// Who gave a task up, when and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cancellation {
    /// When it was cancelled.
    pub at: OffsetDateTime,
    /// Who cancelled it.
    pub by: Sender,
    /// Why, when said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl Task {
    /// Present while the task is cancelled.
    #[must_use]
    pub fn cancellation(&self) -> Option<&Cancellation> {
        self.cancellation.as_ref()
    }

    /// Cancels the task. Its hand-in is forgotten, so nothing of it can be merged; the
    /// assignee stays, to say whose work it was.
    ///
    /// # Errors
    /// Returns [`DomainError::InvalidTransition`] for a done or cancelled task and
    /// [`DomainError::Invalid`] for a reason over 500 characters.
    pub fn cancel(
        &mut self,
        reason: Option<String>,
        by: Sender,
        at: OffsetDateTime,
    ) -> Result<(), DomainError> {
        let reason = reason
            .map(|text| text.trim().to_owned())
            .filter(|text| !text.is_empty());
        if reason
            .as_ref()
            .is_some_and(|text| text.chars().count() > REASON_MAX)
        {
            return Err(DomainError::Invalid {
                field: "reason",
                reason: "must have at most 500 characters",
            });
        }
        self.apply_at(TaskCommand::Cancel, at)?;
        self.set_hand_ins(Vec::new());
        self.cancellation = Some(Cancellation { at, by, reason });
        Ok(())
    }

    /// Brings a cancelled task back as not started, without an assignee.
    ///
    /// # Errors
    /// Returns [`DomainError::InvalidTransition`] unless the task is cancelled.
    pub fn reopen(&mut self, at: OffsetDateTime) -> Result<(), DomainError> {
        self.apply_at(TaskCommand::Reopen, at)?;
        self.cancellation = None;
        self.assignee = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AgentId, ProjectId, RoleName, TaskId, TaskSpec, TaskStatus, TaskTitle};
    use uuid::Uuid;

    fn task() -> Task {
        let mut task = Task::new(
            TaskId::from_uuid(Uuid::nil()),
            ProjectId::from_uuid(Uuid::nil()),
            TaskTitle::new("Maybe").unwrap(),
            TaskSpec::default(),
            RoleName::new("core").unwrap(),
        );
        task.assign(Some(AgentId::from_uuid(Uuid::nil())));
        task
    }

    #[test]
    fn a_reopened_task_is_new_again() {
        let mut task = task();
        let at = OffsetDateTime::UNIX_EPOCH;

        task.cancel(Some("  not needed ".into()), Sender::User, at)
            .unwrap();
        assert_eq!(
            task.cancellation().and_then(|c| c.reason.as_deref()),
            Some("not needed")
        );
        assert!(task.assignee().is_some());
        task.reopen(at).unwrap();

        assert_eq!(*task.status(), TaskStatus::Todo);
        assert_eq!(task.cancellation(), None);
        assert_eq!(task.assignee(), None);
        assert_eq!(task.hand_ins(), []);
    }

    #[test]
    fn a_long_reason_changes_nothing() {
        let mut task = task();

        let refused = task.cancel(
            Some("x".repeat(501)),
            Sender::User,
            OffsetDateTime::UNIX_EPOCH,
        );

        assert!(refused.is_err());
        assert_eq!(*task.status(), TaskStatus::Todo);
    }
}
