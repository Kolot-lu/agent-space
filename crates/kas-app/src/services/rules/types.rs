//! Public rule-service input, view and list filter.

use kas_domain::{MemoryRecord, RecordStatus, RuleIssueKind, RuleMeta, RuleScope};

/// Title, body, scope and tags for a new or edited rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleInput {
    /// One-line rule text.
    pub title: String,
    /// Details and rationale.
    pub body: String,
    /// Where the rule applies.
    pub scope: RuleScope,
    /// Record tags.
    pub tags: Vec<String>,
    /// Why the rule was proposed, if given.
    pub reason: Option<String>,
}

/// A rule record together with its metadata row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleView {
    /// Authored memory record of kind Rule.
    pub record: MemoryRecord,
    /// Scope, source and match timestamps.
    pub meta: RuleMeta,
}

/// List filter. Empty `statuses` means Active only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleFilter {
    /// Statuses to keep; empty selects [`RecordStatus::Active`].
    pub statuses: Vec<RecordStatus>,
    /// Exact tag match, if set.
    pub tag: Option<String>,
    /// Exact scope match, if set.
    pub scope: Option<RuleScope>,
}

/// Duplicate or conflict between two Active rules.
#[derive(Debug, Clone, PartialEq)]
pub struct RulePairIssue {
    /// Duplicate or conflict.
    pub kind: RuleIssueKind,
    /// First rule of the pair.
    pub a: RuleView,
    /// Second rule of the pair.
    pub b: RuleView,
    /// Token Jaccard similarity, 0..=1, rounded to two decimals.
    pub similarity: f64,
}
