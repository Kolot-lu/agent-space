//! What was decided about a task after it was written.

use super::{Task, TaskEdit, TaskStatus};
use crate::{DomainError, Sender};
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use time::OffsetDateTime;

/// Decisions a task may carry.
const DECISIONS_MAX: usize = 20;
/// Characters one decision may have.
const TEXT_MAX: usize = 1_000;

/// One decision: what, by whom and when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskDecision {
    /// When it was added.
    pub at: OffsetDateTime,
    /// Who added it.
    pub by: Sender,
    /// What was decided.
    pub text: String,
}

impl Task {
    /// Decisions about the task, oldest first.
    #[must_use]
    pub fn decisions(&self) -> &[TaskDecision] {
        &self.decisions
    }

    /// The decisions as numbered lines under their heading; `None` when there are none.
    #[must_use]
    pub fn decisions_text(&self) -> Option<String> {
        if self.decisions.is_empty() {
            return None;
        }
        let mut text = String::from("Decisions (newer than the description; they win over it):");
        for (number, decision) in (1..).zip(&self.decisions) {
            let number: u32 = number;
            let _ = write!(text, "\n{number}. {}", decision.text);
        }
        Some(text)
    }

    /// Records a decision.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] for a done or cancelled task, an empty text, one over
    /// 1000 characters or a twenty-first decision.
    pub fn add_decision(
        &mut self,
        text: &str,
        by: Sender,
        at: OffsetDateTime,
    ) -> Result<(), DomainError> {
        self.refuse_finished()?;
        let text = text.trim();
        if text.is_empty() || text.chars().count() > TEXT_MAX {
            return Err(invalid("decision", "must have 1 to 1000 characters"));
        }
        if self.decisions.len() >= DECISIONS_MAX {
            return Err(invalid(
                "decision",
                "a task holds 20 decisions; remove one that no longer counts",
            ));
        }
        self.decisions.push(TaskDecision {
            at,
            by,
            text: text.to_owned(),
        });
        self.text_changed |= self.awaits_approval();
        Ok(())
    }

    /// Takes back decision `number`, counted from 1. The history keeps who removed it, when
    /// and what it said.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] for a done or cancelled task or an unknown number.
    pub fn remove_decision(
        &mut self,
        number: u32,
        by: Sender,
        at: OffsetDateTime,
    ) -> Result<TaskDecision, DomainError> {
        self.refuse_finished()?;
        let index = usize::try_from(number)
            .ok()
            .and_then(|number| number.checked_sub(1))
            .filter(|index| *index < self.decisions.len())
            .ok_or_else(|| invalid("decision", "the task has no decision with this number"))?;
        let removed = self.decisions.remove(index);
        self.remember_edit(TaskEdit {
            at,
            by,
            old_title: None,
            old_description: None,
            removed_decision: Some(removed.text.clone()),
        });
        self.text_changed |= self.awaits_approval();
        Ok(removed)
    }

    fn refuse_finished(&self) -> Result<(), DomainError> {
        if matches!(self.status, TaskStatus::Done | TaskStatus::Cancelled) {
            return Err(invalid(
                "task",
                "a done or cancelled task takes no decisions",
            ));
        }
        Ok(())
    }
}

fn invalid(field: &'static str, reason: &'static str) -> DomainError {
    DomainError::Invalid { field, reason }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ProjectId, RoleName, TaskCommand, TaskId, TaskSpec, TaskTitle};
    use uuid::Uuid;

    fn task() -> Task {
        Task::new(
            TaskId::from_uuid(Uuid::nil()),
            ProjectId::from_uuid(Uuid::nil()),
            TaskTitle::new("Login").unwrap(),
            TaskSpec::default(),
            RoleName::new("core").unwrap(),
        )
    }

    fn add(task: &mut Task, text: &str) -> Result<(), DomainError> {
        task.add_decision(text, Sender::User, OffsetDateTime::UNIX_EPOCH)
    }

    fn remove(task: &mut Task, number: u32) -> Result<TaskDecision, DomainError> {
        task.remove_decision(number, Sender::System, OffsetDateTime::UNIX_EPOCH)
    }

    #[test]
    fn decisions_are_numbered_and_a_removal_leaves_a_trace() {
        let mut task = task();
        assert_eq!(task.decisions_text(), None);
        add(&mut task, " use passkeys ").unwrap();
        add(&mut task, "no captcha").unwrap();

        let text = task.decisions_text().unwrap();
        assert!(text.ends_with("\n1. use passkeys\n2. no captcha"), "{text}");
        assert!(remove(&mut task, 0).is_err());
        assert!(remove(&mut task, 3).is_err());
        assert_eq!(remove(&mut task, 1).unwrap().text, "use passkeys");

        assert_eq!(task.decisions()[0].text, "no captcha");
        let trace = &task.edits()[0];
        assert_eq!(trace.by, Sender::System);
        assert_eq!(trace.removed_decision.as_deref(), Some("use passkeys"));
    }

    #[test]
    fn decisions_are_bounded() {
        let mut task = task();
        assert!(add(&mut task, "  ").is_err());
        assert!(add(&mut task, &"x".repeat(1_001)).is_err());
        add(&mut task, &"é".repeat(1_000)).unwrap();
        for _ in 1..20 {
            add(&mut task, "one more").unwrap();
        }
        assert!(add(&mut task, "too many").is_err());
    }

    #[test]
    fn a_finished_task_takes_none() {
        let mut done = task();
        add(&mut done, "kept").unwrap();
        for command in [
            TaskCommand::Start,
            TaskCommand::SubmitForReview,
            TaskCommand::Approve,
        ] {
            done.apply(command).unwrap();
        }
        let mut cancelled = task();
        cancelled.apply(TaskCommand::Cancel).unwrap();

        for task in [&mut done, &mut cancelled] {
            assert!(add(task, "late").is_err());
            assert!(remove(task, 1).is_err());
        }
    }

    #[test]
    fn a_decision_after_the_hand_in_marks_the_work() {
        let mut task = task();
        task.apply(TaskCommand::Start).unwrap();
        task.apply(TaskCommand::SubmitForReview).unwrap();

        add(&mut task, "also on mobile").unwrap();

        assert!(task.text_changed_after_hand_in());
    }
}
