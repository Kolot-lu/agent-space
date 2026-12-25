//! Rule views and wire inputs ↔ application types.

use super::message::sender;
use super::time::unix_millis;
use super::{api_error, parse_plan_node_id};
use kas_app::{AppError, RuleInput as AppInput, RulePairIssue as AppPair, RuleView as AppView};
use kas_domain::{
    CheckKind as DomainCheck, DomainError, MemoryRecord, RecordStatus as DomainStatus, RoleName,
    RuleCheck as DomainCheckRow, RuleGlob, RuleIssue as DomainIssue,
    RuleIssueKind as DomainIssueKind, RuleScope as DomainScope, RuleSource as DomainSource,
    StaleReason as DomainStale, StaleRule as DomainStaleRule,
};
use kas_protocol::{
    self as wire, ApiError, CheckKind, MemoryRecordId, RecordStatus, RecordVersion, RuleCheck,
    RuleInput, RuleIssue, RuleIssueKind, RulePairIssue, RuleScope, RuleSource, RuleView,
    StaleReason, StaleRule,
};

/// Maps a stored rule onto the wire DTO.
#[must_use]
pub(crate) fn rule_view(view: &AppView) -> RuleView {
    let base = super::memory_record_view(&view.record, &[]);
    RuleView {
        record_id: base.id,
        title: base.title,
        body: base.body,
        tags: base.tags,
        status: base.status,
        scope: rule_scope_out(view.meta.scope()),
        source: rule_source(view.meta.source()),
        reason: view.meta.reason().map(str::to_owned),
        proposed_by: sender(view.meta.proposed_by()),
        enforced_by: view.meta.enforced_by().iter().map(rule_check).collect(),
        last_confirmed_at: view.meta.last_confirmed_at().map(unix_millis),
        last_matched_at: view.meta.last_matched_at().map(unix_millis),
        created_at: base.created_at,
        updated_at: base.created_at,
    }
}

/// Maps a history record onto a version row.
#[must_use]
pub(crate) fn rule_history(records: &[MemoryRecord]) -> Vec<RecordVersion> {
    let Some(current) = records.first() else {
        return Vec::new();
    };
    super::memory_record_view(current, records).history
}

/// Wire list filter → application.
///
/// # Errors
/// Returns a validation error when `scope` is invalid.
pub(crate) fn rule_filter_in(
    statuses: Vec<RecordStatus>,
    tag: Option<String>,
    scope: Option<RuleScope>,
) -> Result<kas_app::RuleFilter, ApiError> {
    Ok(kas_app::RuleFilter {
        statuses: statuses.into_iter().map(record_status_in).collect(),
        tag,
        scope: scope.map(rule_scope_in).transpose()?,
    })
}

/// Wire rule input → application.
///
/// # Errors
/// Returns a validation error when the scope or glob is invalid.
pub(crate) fn rule_input_in(input: RuleInput) -> Result<AppInput, ApiError> {
    Ok(AppInput {
        title: input.title,
        body: input.body,
        scope: rule_scope_in(input.scope)?,
        tags: input.tags,
        reason: input.reason,
    })
}

/// Maps a hygiene hit onto the wire DTO.
#[must_use]
pub(crate) fn rule_issue(issue: &DomainIssue) -> RuleIssue {
    RuleIssue {
        kind: issue_kind(issue.kind),
        other: MemoryRecordId::new(issue.other.to_string()),
        other_title: issue.other_title.clone(),
        similarity: issue.similarity,
    }
}

/// Maps a stale rule onto the wire DTO.
#[must_use]
pub(crate) fn stale_rule(rule: &DomainStaleRule) -> StaleRule {
    StaleRule {
        id: MemoryRecordId::new(rule.id.to_string()),
        title: rule.title.clone(),
        reasons: rule.reasons.iter().map(stale_reason).collect(),
    }
}

/// Maps a conflict pair onto the wire DTO.
#[must_use]
pub(crate) fn rule_pair(pair: &AppPair) -> RulePairIssue {
    RulePairIssue {
        kind: issue_kind(pair.kind),
        a: rule_view(&pair.a),
        b: rule_view(&pair.b),
        similarity: pair.similarity,
    }
}

pub(crate) fn rule_scope_in(scope: RuleScope) -> Result<DomainScope, ApiError> {
    match scope {
        RuleScope::Project => Ok(DomainScope::Project),
        RuleScope::Role { value } => RoleName::new(value)
            .map(DomainScope::Role)
            .map_err(invalid_scope),
        RuleScope::Module { value } => parse_plan_node_id(&value).map(DomainScope::Module),
        RuleScope::Glob { value } => RuleGlob::new(&value)
            .map(DomainScope::Glob)
            .map_err(invalid_scope),
    }
}

fn invalid_scope(err: DomainError) -> ApiError {
    api_error(AppError::Domain(err))
}

pub(crate) fn rule_scope_out(scope: &DomainScope) -> RuleScope {
    match scope {
        DomainScope::Project => RuleScope::Project,
        DomainScope::Role(name) => RuleScope::Role {
            value: name.as_str().to_owned(),
        },
        DomainScope::Module(id) => RuleScope::Module {
            value: wire::PlanNodeId::new(id.to_string()),
        },
        DomainScope::Glob(glob) => RuleScope::Glob {
            value: glob.as_str().to_owned(),
        },
    }
}

fn rule_check(check: &DomainCheckRow) -> RuleCheck {
    RuleCheck {
        kind: check_kind(check.kind),
        reference: check.reference.clone(),
    }
}

fn record_status_in(status: RecordStatus) -> DomainStatus {
    match status {
        RecordStatus::Active => DomainStatus::Active,
        RecordStatus::Proposed => DomainStatus::Proposed,
        RecordStatus::Superseded => DomainStatus::Superseded,
        RecordStatus::Retired => DomainStatus::Retired,
    }
}

fn rule_source(source: DomainSource) -> RuleSource {
    match source {
        DomainSource::User => RuleSource::User,
        DomainSource::Coordinator => RuleSource::Coordinator,
        DomainSource::Agent => RuleSource::Agent,
        DomainSource::Import => RuleSource::Import,
        DomainSource::Correction => RuleSource::Correction,
    }
}

fn check_kind(kind: DomainCheck) -> CheckKind {
    match kind {
        DomainCheck::GitHook => CheckKind::GitHook,
        DomainCheck::LintConfig => CheckKind::LintConfig,
        DomainCheck::CiStep => CheckKind::CiStep,
        DomainCheck::Daemon => CheckKind::Daemon,
    }
}

fn issue_kind(kind: DomainIssueKind) -> RuleIssueKind {
    match kind {
        DomainIssueKind::Duplicate => RuleIssueKind::Duplicate,
        DomainIssueKind::Conflict => RuleIssueKind::Conflict,
    }
}

fn stale_reason(reason: &DomainStale) -> StaleReason {
    match reason {
        DomainStale::Unmatched { weeks } => StaleReason::Unmatched { weeks: *weeks },
        DomainStale::Unconfirmed { weeks } => StaleReason::Unconfirmed { weeks: *weeks },
        DomainStale::DeadGlob(pattern) => StaleReason::DeadGlob {
            value: pattern.clone(),
        },
        DomainStale::MissingModule(id) => StaleReason::MissingModule {
            value: wire::PlanNodeId::new(id.to_string()),
        },
        DomainStale::DeadCheck(reference) => StaleReason::DeadCheck {
            value: reference.clone(),
        },
    }
}

/// Wire check rows → domain checks. Domain validation happens in the service.
#[must_use]
pub(crate) fn rule_checks_in(checks: Vec<RuleCheck>) -> Vec<DomainCheckRow> {
    checks.into_iter().map(rule_check_in).collect()
}

fn rule_check_in(check: RuleCheck) -> DomainCheckRow {
    DomainCheckRow {
        kind: check_kind_in(check.kind),
        reference: check.reference,
    }
}

fn check_kind_in(kind: CheckKind) -> DomainCheck {
    match kind {
        CheckKind::GitHook => DomainCheck::GitHook,
        CheckKind::LintConfig => DomainCheck::LintConfig,
        CheckKind::CiStep => DomainCheck::CiStep,
        CheckKind::Daemon => DomainCheck::Daemon,
    }
}

/// Maps the newest review batch onto the wire DTO.
#[must_use]
pub(crate) fn rule_batch(batch: &kas_app::RuleBatchInfo) -> kas_protocol::RuleBatch {
    kas_protocol::RuleBatch {
        batch_id: batch.id.clone(),
        at_ms: i64::try_from(batch.at.unix_timestamp_nanos() / 1_000_000).unwrap_or(0),
        approved: batch.approved,
        rejected: batch.rejected,
        undoable: batch.undoable,
    }
}
