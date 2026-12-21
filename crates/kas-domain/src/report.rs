//! Stored work reports and project-feed lines.

use crate::{AgentId, DomainError, ProjectId, ReportId, TaskId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

const SUMMARY_MAX_CHARS: usize = 8000;
const FILES_MAX: usize = 200;
const FILE_MAX_CHARS: usize = 300;
const LEARNINGS_MAX: usize = 20;

#[path = "report_feed.rs"]
mod feed;
pub use feed::{FeedEntry, FeedKind};

/// How a unit of work ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportOutcome {
    /// Worker called `complete_task` without blockers. Task → Review.
    Completed,
    /// Worker called `complete_task` with blockers. Task → Review (coordinator decides).
    Blocked,
    /// The agent turned `Failed` (provider error, resume failure) while it had an assigned task.
    Failed,
    /// The agent process exited unexpectedly while it had an assigned task.
    Crashed,
}

/// Unvalidated input for creating a [`Report`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewReport {
    /// Owning project.
    pub project: ProjectId,
    /// Agent the report is about.
    pub agent: AgentId,
    /// Assigned task; `None` only for Failed/Crashed agents without a task.
    pub task: Option<TaskId>,
    /// How the work ended.
    pub outcome: ReportOutcome,
    /// Summary of the work, or the error text for Failed/Crashed.
    pub summary: String,
    /// Files the worker listed as changed.
    pub files_changed: Vec<String>,
    /// Learnings captured with the report.
    pub learnings: Vec<String>,
    /// Blocker text; `Some` if and only if `outcome` is [`ReportOutcome::Blocked`].
    pub blockers: Option<String>,
}

impl NewReport {
    /// Checks summary, lists, blockers and task presence.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when a field fails its rule.
    pub fn validate(&self) -> Result<(), DomainError> {
        validate_summary(&self.summary)?;
        validate_files(&self.files_changed)?;
        validate_learnings(&self.learnings)?;
        validate_blockers(self.outcome, self.blockers.as_deref())?;
        validate_task(self.outcome, self.task)
    }
}

/// A report about one agent's work, delivered to the project coordinator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    id: ReportId,
    project: ProjectId,
    agent: AgentId,
    task: Option<TaskId>,
    outcome: ReportOutcome,
    summary: String,
    files_changed: Vec<String>,
    learnings: Vec<String>,
    blockers: Option<String>,
    created_at: OffsetDateTime,
}

impl Report {
    /// Creates a report after validating summary, lists, blockers and task presence.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when a field fails its rule.
    pub fn new(input: NewReport, id: ReportId, at: OffsetDateTime) -> Result<Self, DomainError> {
        input.validate()?;
        Ok(Self {
            id,
            project: input.project,
            agent: input.agent,
            task: input.task,
            outcome: input.outcome,
            summary: input.summary.trim().to_owned(),
            files_changed: input.files_changed,
            learnings: input.learnings,
            blockers: input.blockers,
            created_at: at,
        })
    }

    /// Report identifier.
    #[must_use]
    pub const fn id(&self) -> ReportId {
        self.id
    }

    /// Owning project.
    #[must_use]
    pub const fn project(&self) -> ProjectId {
        self.project
    }

    /// Agent the report is about.
    #[must_use]
    pub const fn agent(&self) -> AgentId {
        self.agent
    }

    /// Assigned task, if any.
    #[must_use]
    pub const fn task(&self) -> Option<TaskId> {
        self.task
    }

    /// How the work ended.
    #[must_use]
    pub const fn outcome(&self) -> ReportOutcome {
        self.outcome
    }

    /// Summary or error text.
    #[must_use]
    pub fn summary(&self) -> &str {
        &self.summary
    }

    /// Files listed as changed.
    #[must_use]
    pub fn files_changed(&self) -> &[String] {
        &self.files_changed
    }

    /// Learnings captured with the report.
    #[must_use]
    pub fn learnings(&self) -> &[String] {
        &self.learnings
    }

    /// Blocker text when the outcome is [`ReportOutcome::Blocked`].
    #[must_use]
    pub fn blockers(&self) -> Option<&str> {
        self.blockers.as_deref()
    }

    /// When the report was created.
    #[must_use]
    pub const fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }

    /// Maps summary, files, learnings and blockers through `f`. Ids stay unchanged.
    #[must_use]
    pub fn map_text(mut self, mut f: impl FnMut(String) -> String) -> Self {
        self.summary = f(self.summary);
        self.files_changed = self.files_changed.into_iter().map(&mut f).collect();
        self.learnings = self.learnings.into_iter().map(&mut f).collect();
        self.blockers = self.blockers.map(&mut f);
        self
    }
}

fn validate_summary(summary: &str) -> Result<String, DomainError> {
    let summary = summary.trim().to_owned();
    let len = summary.chars().count();
    if len == 0 {
        return Err(DomainError::Invalid {
            field: "summary",
            reason: "must not be empty",
        });
    }
    if len > SUMMARY_MAX_CHARS {
        return Err(DomainError::Invalid {
            field: "summary",
            reason: "must be at most 8000 characters",
        });
    }
    Ok(summary)
}

fn validate_files(files: &[String]) -> Result<(), DomainError> {
    if files.len() > FILES_MAX {
        return Err(DomainError::Invalid {
            field: "files_changed",
            reason: "must have at most 200 entries",
        });
    }
    if files
        .iter()
        .any(|file| file.chars().count() > FILE_MAX_CHARS)
    {
        return Err(DomainError::Invalid {
            field: "files_changed",
            reason: "each entry must be at most 300 characters",
        });
    }
    Ok(())
}

fn validate_learnings(learnings: &[String]) -> Result<(), DomainError> {
    if learnings.len() > LEARNINGS_MAX {
        return Err(DomainError::Invalid {
            field: "learnings",
            reason: "must have at most 20 entries",
        });
    }
    Ok(())
}

fn validate_blockers(outcome: ReportOutcome, blockers: Option<&str>) -> Result<(), DomainError> {
    if (outcome == ReportOutcome::Blocked) == blockers.is_some() {
        return Ok(());
    }
    Err(DomainError::Invalid {
        field: "blockers",
        reason: "must be present if and only if the outcome is blocked",
    })
}

fn validate_task(outcome: ReportOutcome, task: Option<TaskId>) -> Result<(), DomainError> {
    match (outcome, task) {
        (ReportOutcome::Completed | ReportOutcome::Blocked, None) => Err(DomainError::Invalid {
            field: "task",
            reason: "is required unless the outcome is failed or crashed",
        }),
        _ => Ok(()),
    }
}

#[cfg(test)]
#[path = "report_tests.rs"]
mod tests;
