//! Project rules: scope, glob matching, metadata, apply check, hygiene and import.

mod check;
mod dedupe;
mod glob;
mod hygiene;
mod import;
mod input;
mod meta;
mod qualify;
mod scope;

use crate::{PlanNodeId, RoleName};

pub use check::{CheckKind, DaemonCheck, RuleCheck};
pub use dedupe::{rule_dedupe_key, rule_text_key, rule_title_key};
pub use glob::RuleGlob;
pub use hygiene::{
    CHECK_ISSUE_CAP, CONFLICT_MIN_SIMILARITY, CORRECTION_SIMILARITY, DUPLICATE_MIN_SIMILARITY,
    RuleIssue, RuleIssueKind, STALE_WEEKS, StaleReason, StaleRule, classify_pair, has_negation,
    rule_similarity, rule_tokens, scopes_overlap,
};
pub use import::{
    ExportFile, ImportCandidate, RuleFileFormat, make_title, render_rules, rule_import_source,
    split_rule_file, split_rules, without_import_source,
};
pub use input::RuleInput;
pub use meta::{RuleMeta, RuleSource};
pub use qualify::{glob_parts, rule_applies_in, rule_glob_matches};
pub use scope::RuleScope;

/// Role, plan nodes and files a rule is tested against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleTarget {
    /// Agent role, if known.
    pub role: Option<RoleName>,
    /// Task nodes and their ancestors (the caller expands).
    pub nodes: Vec<PlanNodeId>,
    /// Task spec files.
    pub files: Vec<String>,
}

/// True when `scope` applies to `target`.
///
/// Project always applies. Role requires an equal `target.role`. Module requires
/// the node in `target.nodes`. Glob requires any `target.files` path to match.
#[must_use]
pub fn rule_applies(scope: &RuleScope, target: &RuleTarget) -> bool {
    match scope {
        RuleScope::Project => true,
        RuleScope::Role(name) => target.role.as_ref() == Some(name),
        RuleScope::Module(id) => target.nodes.contains(id),
        RuleScope::Glob(glob) => target.files.iter().any(|file| glob.matches(file)),
    }
}
