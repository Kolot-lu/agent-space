//! Project rules: scope, glob matching, metadata and the apply check.

mod glob;
mod meta;
mod scope;

use crate::{PlanNodeId, RoleName};

pub use glob::RuleGlob;
pub use meta::{CheckKind, RuleCheck, RuleMeta, RuleSource};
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
