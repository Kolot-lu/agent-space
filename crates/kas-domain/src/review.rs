//! One task-review request and its result.

use crate::{AgentId, DomainError, ProjectId, ReviewFinding, ReviewId, TaskId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

const SUMMARY_MAX: usize = 2000;
const FINDINGS_MAX: usize = 50;

/// Reviewer verdict on a completed task. The coordinator still decides approve or send-back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewVerdict {
    /// The reviewer would approve the work.
    Approve,
    /// The reviewer would send the work back.
    RequestChanges,
}

/// Lifecycle of one review record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReviewState {
    /// Queued, waiting for the reviewer agent.
    Pending,
    /// The named reviewer is working on this record.
    Running {
        /// Agent that holds this review.
        reviewer: AgentId,
    },
    /// The reviewer submitted a verdict.
    Done {
        /// Submitted verdict.
        verdict: ReviewVerdict,
    },
    /// Cancelled because the task left Review or was decided.
    Cancelled,
}

impl ReviewState {
    /// Stable state name used by storage indexes.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running { .. } => "running",
            Self::Done { .. } => "done",
            Self::Cancelled => "cancelled",
        }
    }

    /// Whether this record is still open.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        matches!(self, Self::Pending | Self::Running { .. })
    }
}

/// One review of a task that entered Review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskReviewRecord {
    id: ReviewId,
    project: ProjectId,
    task: TaskId,
    author: AgentId,
    state: ReviewState,
    summary: Option<String>,
    findings: Vec<ReviewFinding>,
    requested_at: OffsetDateTime,
    finished_at: Option<OffsetDateTime>,
}

impl TaskReviewRecord {
    /// Creates a Pending review for `task` authored by `author`.
    #[must_use]
    pub fn new(
        id: ReviewId,
        project: ProjectId,
        task: TaskId,
        author: AgentId,
        requested_at: OffsetDateTime,
    ) -> Self {
        Self {
            id,
            project,
            task,
            author,
            state: ReviewState::Pending,
            summary: None,
            findings: Vec::new(),
            requested_at,
            finished_at: None,
        }
    }

    /// Review identifier.
    #[must_use]
    pub const fn id(&self) -> ReviewId {
        self.id
    }

    /// Owning project.
    #[must_use]
    pub const fn project(&self) -> ProjectId {
        self.project
    }

    /// Reviewed task.
    #[must_use]
    pub const fn task(&self) -> TaskId {
        self.task
    }

    /// Worker that completed the task.
    #[must_use]
    pub const fn author(&self) -> AgentId {
        self.author
    }

    /// Current state.
    #[must_use]
    pub fn state(&self) -> &ReviewState {
        &self.state
    }

    /// Submitted summary, if any.
    #[must_use]
    pub fn summary(&self) -> Option<&str> {
        self.summary.as_deref()
    }

    /// Submitted findings.
    #[must_use]
    pub fn findings(&self) -> &[ReviewFinding] {
        &self.findings
    }

    /// When the review was requested.
    #[must_use]
    pub const fn requested_at(&self) -> OffsetDateTime {
        self.requested_at
    }

    /// When the review finished or was cancelled.
    #[must_use]
    pub const fn finished_at(&self) -> Option<OffsetDateTime> {
        self.finished_at
    }

    /// Pending → Running.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the record is not Pending.
    pub fn start(&mut self, reviewer: AgentId) -> Result<(), DomainError> {
        if !matches!(self.state, ReviewState::Pending) {
            return Err(invalid_move("start"));
        }
        self.state = ReviewState::Running { reviewer };
        Ok(())
    }

    /// Running → Done after validating summary and findings.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the record is not Running or input exceeds limits.
    pub fn complete(
        &mut self,
        verdict: ReviewVerdict,
        summary: &str,
        findings: Vec<ReviewFinding>,
        at: OffsetDateTime,
    ) -> Result<(), DomainError> {
        if !matches!(self.state, ReviewState::Running { .. }) {
            return Err(invalid_move("complete"));
        }
        let summary = validate_summary(summary)?;
        validate_findings(&findings)?;
        self.state = ReviewState::Done { verdict };
        self.summary = Some(summary);
        self.findings = findings;
        self.finished_at = Some(at);
        Ok(())
    }

    /// Pending or Running → Cancelled.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the record is already Done or Cancelled.
    pub fn cancel(&mut self, at: OffsetDateTime) -> Result<(), DomainError> {
        if !self.state.is_open() {
            return Err(invalid_move("cancel"));
        }
        self.state = ReviewState::Cancelled;
        self.finished_at = Some(at);
        Ok(())
    }

    /// Running → Pending after a reviewer crash.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the record is not Running.
    pub fn requeue(&mut self) -> Result<(), DomainError> {
        if !matches!(self.state, ReviewState::Running { .. }) {
            return Err(invalid_move("requeue"));
        }
        self.state = ReviewState::Pending;
        Ok(())
    }
}

fn invalid_move(command: &'static str) -> DomainError {
    DomainError::Invalid {
        field: "review_state",
        reason: command,
    }
}

fn validate_summary(summary: &str) -> Result<String, DomainError> {
    let trimmed = summary.trim();
    match trimmed.chars().count() {
        0 => Err(DomainError::Invalid {
            field: "review_summary",
            reason: "must not be empty",
        }),
        len if len > SUMMARY_MAX => Err(DomainError::Invalid {
            field: "review_summary",
            reason: "must be at most 2000 characters",
        }),
        _ => Ok(trimmed.to_owned()),
    }
}

fn validate_findings(findings: &[ReviewFinding]) -> Result<(), DomainError> {
    if findings.len() > FINDINGS_MAX {
        return Err(DomainError::Invalid {
            field: "findings",
            reason: "must have at most 50 entries",
        });
    }
    Ok(())
}

#[cfg(test)]
#[path = "review_tests.rs"]
mod tests;
