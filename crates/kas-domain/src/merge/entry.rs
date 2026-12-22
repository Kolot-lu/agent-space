//! One merge-queue entry for a task checkout.

use super::step::MergeStep;
use crate::{DomainError, MergeEntryId, ProjectId, RepoId, TaskId};
use time::OffsetDateTime;

/// How many times advance may lose the target race before the entry is blocked.
pub const MAX_ADVANCE_ATTEMPTS: u32 = 3;

/// Fields needed to create a queued merge-queue entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewMergeEntry {
    /// Stable entry id.
    pub id: MergeEntryId,
    /// Owning project.
    pub project: ProjectId,
    /// Task whose checkout is queued.
    pub task: TaskId,
    /// Repository this entry merges into.
    pub repo: RepoId,
    /// Display name of [`Self::repo`].
    pub repo_name: String,
    /// Agent branch being merged.
    pub branch: String,
    /// Target branch that advances on success.
    pub target: String,
    /// Creation timestamp.
    pub now: OffsetDateTime,
}

/// Stored fields used to rebuild a [`MergeEntry`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreMergeEntry {
    /// New-entry fields plus stored step, attempts and timestamps.
    pub new: NewMergeEntry,
    /// Persisted step.
    pub step: MergeStep,
    /// Failed advance attempts so far.
    pub attempts: u32,
    /// When the entry joined the queue.
    pub queued_at: OffsetDateTime,
    /// Last persisted step change.
    pub updated_at: OffsetDateTime,
}

/// Approved work waiting to merge into one repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeEntry {
    /// Stable entry id.
    id: MergeEntryId,
    /// Owning project.
    project: ProjectId,
    /// Task whose checkout is queued.
    task: TaskId,
    /// Repository this entry merges into.
    repo: RepoId,
    /// Display name of [`Self::repo`].
    repo_name: String,
    /// Agent branch being merged.
    branch: String,
    /// Target branch that advances on success.
    target: String,
    /// Current queue step.
    step: MergeStep,
    /// Advance attempts after the target moved.
    attempts: u32,
    /// When the entry first joined the queue.
    queued_at: OffsetDateTime,
    /// Last persisted step change.
    updated_at: OffsetDateTime,
}

impl MergeEntry {
    /// Builds a queued entry after validating names.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `repo_name`, `branch` or `target` is empty.
    pub fn new(params: NewMergeEntry) -> Result<Self, DomainError> {
        let now = params.now;
        Self::restore(RestoreMergeEntry {
            new: params,
            step: MergeStep::Queued,
            attempts: 0,
            queued_at: now,
            updated_at: now,
        })
    }

    /// Rebuilds an entry from stored fields.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when stored names fail validation.
    pub fn restore(params: RestoreMergeEntry) -> Result<Self, DomainError> {
        let repo_name = take_label(params.new.repo_name, "repo_name")?;
        let branch = take_label(params.new.branch, "branch")?;
        let target = take_label(params.new.target, "target")?;
        Ok(Self {
            id: params.new.id,
            project: params.new.project,
            task: params.new.task,
            repo: params.new.repo,
            repo_name,
            branch,
            target,
            step: params.step,
            attempts: params.attempts,
            queued_at: params.queued_at,
            updated_at: params.updated_at,
        })
    }

    /// Entry identifier.
    #[must_use]
    pub const fn id(&self) -> MergeEntryId {
        self.id
    }

    /// Owning project.
    #[must_use]
    pub const fn project(&self) -> ProjectId {
        self.project
    }

    /// Task this entry belongs to.
    #[must_use]
    pub const fn task(&self) -> TaskId {
        self.task
    }

    /// Repository being merged into.
    #[must_use]
    pub const fn repo(&self) -> RepoId {
        self.repo
    }

    /// Repository display name.
    #[must_use]
    pub fn repo_name(&self) -> &str {
        &self.repo_name
    }

    /// Agent branch to merge.
    #[must_use]
    pub fn branch(&self) -> &str {
        &self.branch
    }

    /// Target branch name.
    #[must_use]
    pub fn target(&self) -> &str {
        &self.target
    }

    /// Current step.
    #[must_use]
    pub const fn step(&self) -> &MergeStep {
        &self.step
    }

    /// Failed advance attempts so far.
    #[must_use]
    pub const fn attempts(&self) -> u32 {
        self.attempts
    }

    /// When the entry joined the queue (also used to place it at the head).
    #[must_use]
    pub const fn queued_at(&self) -> OffsetDateTime {
        self.queued_at
    }

    /// Last step change.
    #[must_use]
    pub const fn updated_at(&self) -> OffsetDateTime {
        self.updated_at
    }

    /// Whether the worker still owns this entry (not final and not blocked).
    #[must_use]
    pub const fn is_active(&self) -> bool {
        !self.step.is_final() && !matches!(self.step, MergeStep::Blocked { .. })
    }

    /// Moves to `step` when the transition is allowed.
    ///
    /// # Errors
    /// Returns [`DomainError::InvalidTransition`] when the order is not allowed.
    pub fn advance_to(&mut self, step: MergeStep, now: OffsetDateTime) -> Result<(), DomainError> {
        if !transition_allowed(&self.step, &step) {
            return Err(DomainError::InvalidTransition {
                machine: "merge",
                from: self.step.name(),
                command: step.name(),
            });
        }
        self.step = step;
        self.updated_at = now;
        Ok(())
    }

    /// Records one lost advance race.
    pub fn record_attempt(&mut self, now: OffsetDateTime) {
        self.attempts = self.attempts.saturating_add(1);
        self.updated_at = now;
    }

    /// Places this queued entry at `queued_at` (head of the repo queue).
    pub fn set_queued_at(&mut self, queued_at: OffsetDateTime, now: OffsetDateTime) {
        self.queued_at = queued_at;
        self.updated_at = now;
    }
}

fn take_label(value: String, field: &'static str) -> Result<String, DomainError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Invalid {
            field,
            reason: "must not be empty",
        });
    }
    if trimmed.len() == value.len() {
        Ok(value)
    } else {
        Ok(trimmed.to_owned())
    }
}

fn transition_allowed(from: &MergeStep, to: &MergeStep) -> bool {
    matches!(
        (from, to),
        (MergeStep::Queued, MergeStep::Updating)
            | (
                MergeStep::Updating,
                MergeStep::Checking { .. } | MergeStep::Merged { .. },
            )
            | (
                MergeStep::Checking { .. },
                MergeStep::Checking { .. } | MergeStep::Advancing,
            )
            | (
                MergeStep::Advancing,
                MergeStep::Merged { .. } | MergeStep::Queued,
            )
            | (
                MergeStep::Queued
                    | MergeStep::Updating
                    | MergeStep::Checking { .. }
                    | MergeStep::Advancing,
                MergeStep::SentBack { .. } | MergeStep::Blocked { .. } | MergeStep::Cancelled,
            )
            | (
                MergeStep::Updating | MergeStep::Checking { .. },
                MergeStep::Queued,
            )
            | (
                MergeStep::Blocked { .. },
                MergeStep::Queued | MergeStep::Cancelled,
            )
    )
}
