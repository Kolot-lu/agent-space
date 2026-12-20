//! Short text formatting for rule MCP tools.

use super::format_sender;
use kas_app::{RuleView, rule_issue_line};
use kas_domain::{MemoryRecordId, RuleIssue, StaleReason, StaleRule};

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

/// Proposal id line plus duplicate/conflict lines.
#[must_use]
pub(crate) fn format_propose_answer(id: MemoryRecordId, issues: &[RuleIssue]) -> String {
    let mut text = format!("{id} waits for the user");
    for issue in issues {
        text.push('\n');
        text.push_str(&rule_issue_line(issue));
    }
    text
}

/// One line per stale rule: `title — reasons`.
#[must_use]
pub(crate) fn format_stale_rules(rules: &[StaleRule]) -> String {
    if rules.is_empty() {
        return "(no stale rules)".into();
    }
    rules
        .iter()
        .map(|rule| format!("{} — {}", rule.title, format_reasons(&rule.reasons)))
        .collect::<Vec<_>>()
        .join("\n")
}

fn format_reasons(reasons: &[StaleReason]) -> String {
    reasons
        .iter()
        .map(|reason| match reason {
            StaleReason::Unmatched { weeks } => format!("unmatched {weeks} weeks"),
            StaleReason::Unconfirmed { weeks } => format!("unconfirmed {weeks} weeks"),
            StaleReason::DeadGlob(_) => "glob matches no file".into(),
            StaleReason::MissingModule(_) => "missing module".into(),
            StaleReason::DeadCheck(reference) => format!("check file is gone: {reference}"),
        })
        .collect::<Vec<_>>()
        .join("; ")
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
