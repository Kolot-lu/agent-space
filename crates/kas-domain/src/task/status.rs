//! Task workflow state machine.

use crate::DomainError;
use serde::{Deserialize, Serialize};

/// Status a blocked task returns to when unblocked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResumeStatus {
    /// Return to todo.
    Todo,
    /// Return to in progress.
    InProgress,
    /// Return to review.
    Review,
}

/// Workflow status of a task.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
    /// Temporarily blocked; remembers where to resume.
    Blocked {
        /// Status to restore on unblock.
        resume_to: ResumeStatus,
    },
    /// No longer wanted: never merged and not counted as work. Only [`TaskCommand::Reopen`]
    /// leaves it.
    Cancelled,
}

/// Commands that drive [`TaskStatus`] transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskCommand {
    /// Start work from todo.
    Start,
    /// Submit work for review.
    SubmitForReview,
    /// Approve reviewed work.
    Approve,
    /// Send reviewed work back to in progress.
    RequestChanges,
    /// Block the task, remembering the current status.
    Block,
    /// Unblock and restore the remembered status.
    Unblock,
    /// Give the task up, from any status but done.
    Cancel,
    /// Bring a cancelled task back as not started.
    Reopen,
}

impl TaskStatus {
    /// Applies a command, returning the next status or [`DomainError::InvalidTransition`].
    ///
    /// # Errors
    /// Returns [`DomainError::InvalidTransition`] when the command is not allowed.
    pub fn transition(&self, command: TaskCommand) -> Result<Self, DomainError> {
        match (self, command) {
            (Self::Todo, TaskCommand::Start) | (Self::Review, TaskCommand::RequestChanges) => {
                Ok(Self::InProgress)
            }
            (Self::InProgress, TaskCommand::SubmitForReview) => Ok(Self::Review),
            (Self::Review, TaskCommand::Approve) => Ok(Self::Done),
            (Self::Todo, TaskCommand::Block) => Ok(Self::Blocked {
                resume_to: ResumeStatus::Todo,
            }),
            (Self::InProgress, TaskCommand::Block) => Ok(Self::Blocked {
                resume_to: ResumeStatus::InProgress,
            }),
            (Self::Review, TaskCommand::Block) => Ok(Self::Blocked {
                resume_to: ResumeStatus::Review,
            }),
            (Self::Blocked { resume_to }, TaskCommand::Unblock) => Ok(match *resume_to {
                ResumeStatus::Todo => Self::Todo,
                ResumeStatus::InProgress => Self::InProgress,
                ResumeStatus::Review => Self::Review,
            }),
            (
                Self::Todo | Self::InProgress | Self::Review | Self::Blocked { .. },
                TaskCommand::Cancel,
            ) => Ok(Self::Cancelled),
            (Self::Cancelled, TaskCommand::Reopen) => Ok(Self::Todo),
            (from, command) => Err(DomainError::InvalidTransition {
                machine: "task",
                from: from.name(),
                command: command.name(),
            }),
        }
    }

    /// Stable `snake_case` name used in errors and diagnostics.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::InProgress => "in_progress",
            Self::Review => "review",
            Self::Done => "done",
            Self::Blocked { .. } => "blocked",
            Self::Cancelled => "cancelled",
        }
    }
}

impl TaskCommand {
    /// Stable `snake_case` name used in errors and diagnostics.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::SubmitForReview => "submit_for_review",
            Self::Approve => "approve",
            Self::RequestChanges => "request_changes",
            Self::Block => "block",
            Self::Unblock => "unblock",
            Self::Cancel => "cancel",
            Self::Reopen => "reopen",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowed_transitions() {
        let cases: &[(TaskStatus, TaskCommand, TaskStatus)] = &[
            (TaskStatus::Todo, TaskCommand::Start, TaskStatus::InProgress),
            (
                TaskStatus::InProgress,
                TaskCommand::SubmitForReview,
                TaskStatus::Review,
            ),
            (TaskStatus::Review, TaskCommand::Approve, TaskStatus::Done),
            (
                TaskStatus::Review,
                TaskCommand::RequestChanges,
                TaskStatus::InProgress,
            ),
            (
                TaskStatus::Todo,
                TaskCommand::Block,
                TaskStatus::Blocked {
                    resume_to: ResumeStatus::Todo,
                },
            ),
            (
                TaskStatus::InProgress,
                TaskCommand::Block,
                TaskStatus::Blocked {
                    resume_to: ResumeStatus::InProgress,
                },
            ),
            (
                TaskStatus::Review,
                TaskCommand::Block,
                TaskStatus::Blocked {
                    resume_to: ResumeStatus::Review,
                },
            ),
        ];
        for (from, command, expected) in cases {
            assert_eq!(from.transition(*command).unwrap(), *expected);
        }
    }

    #[test]
    fn block_unblock_returns_to_each_resume_state() {
        let resumes = [
            (TaskStatus::Todo, ResumeStatus::Todo, TaskStatus::Todo),
            (
                TaskStatus::InProgress,
                ResumeStatus::InProgress,
                TaskStatus::InProgress,
            ),
            (TaskStatus::Review, ResumeStatus::Review, TaskStatus::Review),
        ];
        for (from, resume_to, expected) in resumes {
            let blocked = from.transition(TaskCommand::Block).unwrap();
            assert_eq!(blocked, TaskStatus::Blocked { resume_to });
            assert_eq!(blocked.transition(TaskCommand::Unblock).unwrap(), expected);
        }
    }

    #[test]
    fn done_rejects_every_command() {
        for command in [
            TaskCommand::Start,
            TaskCommand::SubmitForReview,
            TaskCommand::Approve,
            TaskCommand::RequestChanges,
            TaskCommand::Block,
            TaskCommand::Unblock,
        ] {
            let err = TaskStatus::Done.transition(command).unwrap_err();
            assert_eq!(
                err,
                DomainError::InvalidTransition {
                    machine: "task",
                    from: "done",
                    command: command.name(),
                }
            );
        }
    }

    #[test]
    fn block_on_blocked_rejected() {
        let blocked = TaskStatus::Blocked {
            resume_to: ResumeStatus::Todo,
        };
        let err = blocked.transition(TaskCommand::Block).unwrap_err();
        assert_eq!(
            err,
            DomainError::InvalidTransition {
                machine: "task",
                from: "blocked",
                command: "block",
            }
        );
    }

    #[test]
    fn cancel_leaves_every_open_status_and_only_reopen_brings_it_back() {
        for from in [
            TaskStatus::Todo,
            TaskStatus::InProgress,
            TaskStatus::Review,
            TaskStatus::Blocked {
                resume_to: ResumeStatus::Review,
            },
        ] {
            let cancelled = from.transition(TaskCommand::Cancel).unwrap();
            assert_eq!(cancelled, TaskStatus::Cancelled);
        }
        assert!(TaskStatus::Done.transition(TaskCommand::Cancel).is_err());
        for command in [
            TaskCommand::Start,
            TaskCommand::SubmitForReview,
            TaskCommand::Approve,
            TaskCommand::Block,
            TaskCommand::Cancel,
        ] {
            assert!(TaskStatus::Cancelled.transition(command).is_err());
        }
        assert_eq!(
            TaskStatus::Cancelled.transition(TaskCommand::Reopen),
            Ok(TaskStatus::Todo)
        );
    }
}
