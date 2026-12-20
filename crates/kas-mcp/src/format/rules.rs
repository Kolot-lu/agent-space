//! Short text formatting for rule MCP tools.

use super::format_sender;
use kas_app::RuleView;

/// One line per rule: `id scope title`.
#[must_use]
pub(crate) fn format_rules(views: &[RuleView]) -> String {
    if views.is_empty() {
        return "(no rules)".into();
    }
    views
        .iter()
        .map(|view| {
            format!(
                "{} {} {}",
                view.record.id(),
                view.meta.scope(),
                view.record.title()
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Proposed rules with reason and proposer.
#[must_use]
pub(crate) fn format_rule_proposals(views: &[RuleView]) -> String {
    if views.is_empty() {
        return "(no proposals)".into();
    }
    views
        .iter()
        .map(|view| {
            let reason = view.meta.reason().unwrap_or("-");
            format!(
                "{} {} reason={} by={}",
                view.record.id(),
                view.record.title(),
                reason,
                format_sender(view.meta.proposed_by())
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// First sentence of `text`, trimmed and capped at 120 characters.
#[must_use]
pub(crate) fn rule_title(text: &str) -> String {
    let trimmed = text.trim();
    let sentence = trimmed
        .split_inclusive(['.', '!', '?'])
        .next()
        .unwrap_or(trimmed)
        .trim();
    sentence.chars().take(120).collect()
}
