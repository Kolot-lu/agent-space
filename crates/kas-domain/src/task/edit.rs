//! Changing what a task asks for, and the history of those changes.

use super::{ResumeStatus, Task, TaskStatus};
use crate::{DomainError, Sender, TaskTitle};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Edits a task remembers; the oldest is forgotten first.
const EDITS_KEPT: usize = 20;
/// Characters of a replaced description kept in the history.
const OLD_DESCRIPTION_MAX: usize = 8_000;

/// One change of a task's text: who made it and what it replaced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskEdit {
    /// When it was changed.
    pub at: OffsetDateTime,
    /// Who changed it.
    pub by: Sender,
    /// The replaced title, when the title changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_title: Option<String>,
    /// The replaced description, when the description changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_description: Option<String>,
    /// A decision that was taken back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed_decision: Option<String>,
}

impl Task {
    /// Changes of the task's text, oldest first.
    #[must_use]
    pub fn edits(&self) -> &[TaskEdit] {
        &self.edits
    }

    /// Whether the text changed after the work waiting for review was handed in.
    #[must_use]
    pub fn text_changed_after_hand_in(&self) -> bool {
        self.text_changed
    }

    /// Whether the handed-in work is waiting for approval, blocked or not.
    #[must_use]
    pub fn awaits_approval(&self) -> bool {
        matches!(
            self.status,
            TaskStatus::Review
                | TaskStatus::Blocked {
                    resume_to: ResumeStatus::Review
                }
        )
    }

    /// Replaces the title, the description or both; `None` leaves a field as it is.
    /// Returns whether anything changed: a call that changes nothing leaves no history.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] for a done or cancelled task.
    pub fn edit(
        &mut self,
        title: Option<TaskTitle>,
        description: Option<String>,
        by: Sender,
        at: OffsetDateTime,
    ) -> Result<bool, DomainError> {
        if matches!(self.status, TaskStatus::Done | TaskStatus::Cancelled) {
            return Err(DomainError::Invalid {
                field: "task",
                reason: "a done or cancelled task cannot be edited",
            });
        }
        let title = title.filter(|title| *title != self.title);
        let description = description.filter(|text| *text != self.spec.description);
        if title.is_none() && description.is_none() {
            return Ok(false);
        }
        let old_title = title.map(|title| {
            std::mem::replace(&mut self.title, title)
                .as_str()
                .to_owned()
        });
        let old_description =
            description.map(|text| shortened(std::mem::replace(&mut self.spec.description, text)));
        self.remember_edit(TaskEdit {
            at,
            by,
            old_title,
            old_description,
            removed_decision: None,
        });
        self.text_changed |= self.awaits_approval();
        Ok(true)
    }

    pub(super) fn remember_edit(&mut self, edit: TaskEdit) {
        self.edits.push(edit);
        let surplus = self.edits.len().saturating_sub(EDITS_KEPT);
        self.edits.drain(..surplus);
    }
}

fn shortened(text: String) -> String {
    match text.char_indices().nth(OLD_DESCRIPTION_MAX) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ProjectId, RoleName, TaskCommand, TaskId, TaskSpec};
    use uuid::Uuid;

    fn task() -> Task {
        Task::new(
            TaskId::from_uuid(Uuid::nil()),
            ProjectId::from_uuid(Uuid::nil()),
            TaskTitle::new("Old").unwrap(),
            TaskSpec {
                description: "first".into(),
                ..TaskSpec::default()
            },
            RoleName::new("core").unwrap(),
        )
    }

    fn edit(task: &mut Task, title: Option<&str>, description: Option<&str>) -> bool {
        task.edit(
            title.map(|title| TaskTitle::new(title).unwrap()),
            description.map(str::to_owned),
            Sender::User,
            OffsetDateTime::UNIX_EPOCH,
        )
        .unwrap()
    }

    #[test]
    fn a_field_left_out_stays_and_the_old_text_is_kept() {
        let mut task = task();

        assert!(edit(&mut task, Some("New"), None));
        assert!(edit(&mut task, None, Some("second")));

        assert_eq!(task.title().as_str(), "New");
        assert_eq!(task.spec().description, "second");
        let [first, second] = task.edits() else {
            panic!("two edits");
        };
        assert_eq!(first.old_title.as_deref(), Some("Old"));
        assert_eq!(first.old_description, None);
        assert_eq!(second.old_description.as_deref(), Some("first"));
    }

    #[test]
    fn a_change_of_nothing_leaves_no_history() {
        let mut task = task();

        assert!(!edit(&mut task, Some("Old"), Some("first")));
        assert!(!edit(&mut task, None, None));

        assert_eq!(task.edits(), []);
    }

    #[test]
    fn the_history_is_bounded() {
        let mut task = task();
        for number in 0..25 {
            edit(&mut task, Some(&format!("title {number}")), None);
        }

        assert_eq!(task.edits().len(), 20);
        assert_eq!(task.edits()[0].old_title.as_deref(), Some("title 4"));
    }

    #[test]
    fn a_done_task_is_not_edited() {
        let mut task = task();
        for command in [
            TaskCommand::Start,
            TaskCommand::SubmitForReview,
            TaskCommand::Approve,
        ] {
            task.apply(command).unwrap();
        }

        let refused = task.edit(
            None,
            Some("x".into()),
            Sender::User,
            OffsetDateTime::UNIX_EPOCH,
        );

        assert!(refused.is_err());
    }

    #[test]
    fn a_change_in_review_is_marked_until_the_next_hand_in() {
        let mut task = task();
        task.apply(TaskCommand::Start).unwrap();
        edit(&mut task, None, Some("while working"));
        task.apply(TaskCommand::SubmitForReview).unwrap();
        assert!(!task.text_changed_after_hand_in());

        edit(&mut task, None, Some("after the hand-in"));
        assert!(task.text_changed_after_hand_in());

        task.apply(TaskCommand::RequestChanges).unwrap();
        task.apply(TaskCommand::SubmitForReview).unwrap();
        assert!(!task.text_changed_after_hand_in());
    }
}
