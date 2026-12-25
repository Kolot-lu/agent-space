//! Project rules: propose, activate, select for a task and keep search chunks current.

mod batch;
mod checks;
mod corrections;
mod files;
mod gate;
mod hygiene;
mod import;
mod notify;
mod proposals;
mod query;
mod review;
mod select;
mod service;
mod types;
mod write;

pub use batch::{RuleBatchInfo, RuleUndoOutcome};
pub use gate::RuleGate;
pub use review::{RuleDecision, RuleReview, RuleReviewResult};
pub use select::{RuleSelection, RuleSelector};
pub use service::RulesService;
pub use types::{
    ImportPreview, ImportPreviewItem, ImportSource, RuleFilter, RuleInput, RulePairIssue, RuleView,
};

/// One user-facing line for a duplicate or conflict hit.
#[must_use]
pub fn rule_issue_line(issue: &kas_domain::RuleIssue) -> String {
    match issue.kind {
        kas_domain::RuleIssueKind::Duplicate => {
            format!("possible duplicate of \"{}\"", issue.other_title)
        }
        kas_domain::RuleIssueKind::Conflict => {
            format!("possible conflict with \"{}\"", issue.other_title)
        }
    }
}
