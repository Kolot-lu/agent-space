//! Ordered project phases. Status is derived from tasks, never stored.

use super::validate::{
    normalize_phase_name, validate_criteria, validate_goal, validate_phase_number,
};
use crate::{DomainError, PhaseId, ProjectId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Unvalidated fields for creating or updating a [`Phase`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhaseInput {
    /// 1-based number. `None` means append (service).
    pub number: Option<u32>,
    /// Name, trimmed to 1..=80 characters.
    pub name: String,
    /// Goal, at most 1000 characters.
    pub goal: String,
    /// Exit criteria, at most 20 items of at most 300 characters.
    pub exit_criteria: Vec<String>,
}

/// Ordered phase of a project plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Phase {
    id: PhaseId,
    project: ProjectId,
    number: u32,
    name: String,
    goal: String,
    exit_criteria: Vec<String>,
    created_at: OffsetDateTime,
}

impl Phase {
    /// Creates a phase numbered `number` (1-based).
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when fields fail their rules.
    pub fn new(
        id: PhaseId,
        project: ProjectId,
        input: PhaseInput,
        number: u32,
        now: OffsetDateTime,
    ) -> Result<Self, DomainError> {
        Self::restore(
            id,
            project,
            number,
            input.name,
            input.goal,
            input.exit_criteria,
            now,
        )
    }

    /// Rebuilds a phase from stored fields after the same validation as [`Self::new`].
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when fields fail their rules.
    pub fn restore(
        id: PhaseId,
        project: ProjectId,
        number: u32,
        name: String,
        goal: String,
        exit_criteria: Vec<String>,
        created_at: OffsetDateTime,
    ) -> Result<Self, DomainError> {
        validate_phase_number(number)?;
        let mut name = name;
        name = normalize_phase_name(&name)?;
        validate_goal(&goal)?;
        validate_criteria(&exit_criteria)?;
        Ok(Self {
            id,
            project,
            number,
            name,
            goal,
            exit_criteria,
            created_at,
        })
    }

    /// Replaces editable fields. Id, project and `created_at` stay fixed.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when fields fail their rules.
    pub fn update(&mut self, input: PhaseInput, number: u32) -> Result<(), DomainError> {
        let rebuilt = Self::restore(
            self.id,
            self.project,
            number,
            input.name,
            input.goal,
            input.exit_criteria,
            self.created_at,
        )?;
        *self = rebuilt;
        Ok(())
    }

    /// Phase identifier.
    #[must_use]
    pub fn id(&self) -> PhaseId {
        self.id
    }

    /// Owning project.
    #[must_use]
    pub fn project(&self) -> ProjectId {
        self.project
    }

    /// 1-based number, unique per project.
    #[must_use]
    pub fn number(&self) -> u32 {
        self.number
    }

    /// Name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Goal.
    #[must_use]
    pub fn goal(&self) -> &str {
        &self.goal
    }

    /// Exit criteria.
    #[must_use]
    pub fn exit_criteria(&self) -> &[String] {
        &self.exit_criteria
    }

    /// Creation time.
    #[must_use]
    pub fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }
}
