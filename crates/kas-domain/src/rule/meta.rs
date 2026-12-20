//! Rule metadata stored next to a [`crate::MemoryRecord`] of kind Rule.

use super::RuleScope;
use super::check::prepare_checks;
use crate::{DomainError, MemoryRecordId, RuleCheck, Sender};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

const REASON_MAX_CHARS: usize = 500;
const CHECKS_MAX: usize = 10;

/// Who proposed or imported a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleSource {
    /// Added by the user.
    User,
    /// Proposed by the coordinator.
    Coordinator,
    /// Proposed by a worker agent.
    Agent,
    /// Imported from an existing rules file.
    Import,
    /// Proposed from a repeated correction.
    Correction,
}

/// Metadata for a rule record. Status lives on the record, not here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleMeta {
    record: MemoryRecordId,
    scope: RuleScope,
    source: RuleSource,
    reason: Option<String>,
    proposed_by: Sender,
    enforced_by: Vec<RuleCheck>,
    last_confirmed_at: Option<OffsetDateTime>,
    last_matched_at: Option<OffsetDateTime>,
}

impl RuleMeta {
    /// Creates metadata for a newly stored rule. Confirmation and match times start unset.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `reason` or `enforced_by` fail their limits.
    pub fn new(
        record: MemoryRecordId,
        scope: RuleScope,
        source: RuleSource,
        reason: Option<String>,
        proposed_by: Sender,
        enforced_by: Vec<RuleCheck>,
    ) -> Result<Self, DomainError> {
        let enforced_by = prepare_checks(enforced_by)?;
        Self::restore(
            record,
            scope,
            source,
            reason,
            proposed_by,
            enforced_by,
            None,
            None,
        )
    }

    /// Rebuilds metadata from stored fields.
    ///
    /// Check count and reason length are validated. Individual references are not,
    /// so previously stored rows still load.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `reason` or `enforced_by` fail their limits.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        record: MemoryRecordId,
        scope: RuleScope,
        source: RuleSource,
        reason: Option<String>,
        proposed_by: Sender,
        enforced_by: Vec<RuleCheck>,
        last_confirmed_at: Option<OffsetDateTime>,
        last_matched_at: Option<OffsetDateTime>,
    ) -> Result<Self, DomainError> {
        validate_reason(reason.as_deref())?;
        validate_checks(&enforced_by)?;
        Ok(Self {
            record,
            scope,
            source,
            reason,
            proposed_by,
            enforced_by,
            last_confirmed_at,
            last_matched_at,
        })
    }

    /// Replaces the scope.
    pub fn set_scope(&mut self, scope: RuleScope) {
        self.scope = scope;
    }

    /// Replaces the enforcing checks.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when a reference is invalid, checks repeat,
    /// or more than 10 checks are given.
    pub fn set_checks(&mut self, checks: Vec<RuleCheck>) -> Result<(), DomainError> {
        let checks = prepare_checks(checks)?;
        validate_checks(&checks)?;
        self.enforced_by = checks;
        Ok(())
    }

    /// Records that the rule was confirmed at `now`.
    pub fn confirm(&mut self, now: OffsetDateTime) {
        self.last_confirmed_at = Some(now);
    }

    /// Records that the rule matched a task at `now`.
    pub fn matched(&mut self, now: OffsetDateTime) {
        self.last_matched_at = Some(now);
    }

    /// Record this metadata belongs to.
    #[must_use]
    pub fn record(&self) -> MemoryRecordId {
        self.record
    }

    /// Scope.
    #[must_use]
    pub fn scope(&self) -> &RuleScope {
        &self.scope
    }

    /// Source.
    #[must_use]
    pub fn source(&self) -> RuleSource {
        self.source
    }

    /// Proposal reason, if any.
    #[must_use]
    pub fn reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }

    /// Who proposed the rule.
    #[must_use]
    pub fn proposed_by(&self) -> &Sender {
        &self.proposed_by
    }

    /// Enforcing checks.
    #[must_use]
    pub fn enforced_by(&self) -> &[RuleCheck] {
        &self.enforced_by
    }

    /// Last confirmation time.
    #[must_use]
    pub fn last_confirmed_at(&self) -> Option<OffsetDateTime> {
        self.last_confirmed_at
    }

    /// Last time the rule matched a task.
    #[must_use]
    pub fn last_matched_at(&self) -> Option<OffsetDateTime> {
        self.last_matched_at
    }
}

fn validate_reason(reason: Option<&str>) -> Result<(), DomainError> {
    if reason.is_some_and(|text| text.chars().count() > REASON_MAX_CHARS) {
        Err(DomainError::Invalid {
            field: "reason",
            reason: "must be at most 500 characters",
        })
    } else {
        Ok(())
    }
}

fn validate_checks(checks: &[RuleCheck]) -> Result<(), DomainError> {
    if checks.len() > CHECKS_MAX {
        Err(DomainError::Invalid {
            field: "enforced_by",
            reason: "must have at most 10 checks",
        })
    } else {
        Ok(())
    }
}
