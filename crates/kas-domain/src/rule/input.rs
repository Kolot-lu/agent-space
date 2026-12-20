//! Unvalidated fields for creating or editing a project rule.

use super::RuleScope;
use serde::{Deserialize, Serialize};

/// Title, body, scope and tags for a new or edited rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
