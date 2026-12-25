//! Short text formatting for rule MCP tools.

use super::format_sender;
use kas_app::{RuleView, rule_issue_line};
use kas_domain::{MemoryRecordId, RuleIssue, RuleSource, StaleReason, StaleRule};
use std::collections::BTreeMap;
use std::fmt::Write as _;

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

/// Proposed rules with reason and proposer, one line each.
#[must_use]
fn format_rule_proposals(views: &[RuleView]) -> String {
    if views.is_empty() {
        return "(no proposals)".into();
    }
    views
        .iter()
        .map(|view| {
            format!(
                "{} {} src={} reason={} by={}",
                view.record.id(),
                view.record.title(),
                source_name(view.meta.source()),
                view.meta.reason().unwrap_or("-"),
                format_sender(view.meta.proposed_by())
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// One page of the full listing plus a hint to the next page.
#[must_use]
pub(crate) fn format_rule_proposals_page(
    views: &[RuleView],
    offset: usize,
    limit: usize,
) -> String {
    let total = views.len();
    let page: Vec<RuleView> = views.iter().skip(offset).take(limit).cloned().collect();
    let mut text = format_rule_proposals(&page);
    let end = offset + page.len();
    if end < total {
        let _ = write!(
            text,
            "\n(showing {}-{end} of {total}; offset={end} for more)",
            offset + 1
        );
    }
    text
}

/// Counts by source, scope and tag plus a few titles per source; the cheap first look at many proposals.
#[must_use]
pub(crate) fn format_proposal_summary(views: &[RuleView]) -> String {
    let mut text = format!("{} proposals", views.len());
    let sources = counted(
        views
            .iter()
            .map(|view| source_name(view.meta.source()).to_owned()),
    );
    let _ = write!(text, "\nby source: {}", join_counts(&sources, usize::MAX));
    let scopes = counted(views.iter().map(|view| view.meta.scope().to_string()));
    let _ = write!(text, "\nby scope: {}", join_counts(&scopes, SUMMARY_GROUPS));
    let tags = counted(
        views
            .iter()
            .flat_map(|view| view.record.tags().iter().cloned()),
    );
    if !tags.is_empty() {
        let _ = write!(text, "\nby tag: {}", join_counts(&tags, SUMMARY_GROUPS));
    }
    for (source, count) in &sources {
        let _ = write!(text, "\n{source} ({count}), first {SUMMARY_TITLES}:");
        let mine = views
            .iter()
            .filter(|view| source_name(view.meta.source()) == source);
        for view in mine.take(SUMMARY_TITLES) {
            let title: String = view
                .record
                .title()
                .chars()
                .take(SUMMARY_TITLE_CHARS)
                .collect();
            let _ = write!(text, "\n  {} {title}", view.record.id());
        }
    }
    text.push_str(
        "\nDecide in bulk with review_rule_proposals selectors (source, tag, scope or all); \
         read more with full=true (paged), a source/tag/scope filter or ids",
    );
    text
}

const SUMMARY_TITLES: usize = 5;
const SUMMARY_TITLE_CHARS: usize = 70;
const SUMMARY_GROUPS: usize = 12;

/// Groups by key, largest first, ties by key.
fn counted(keys: impl Iterator<Item = String>) -> Vec<(String, usize)> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for key in keys {
        *counts.entry(key).or_default() += 1;
    }
    let mut groups: Vec<(String, usize)> = counts.into_iter().collect();
    groups.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    groups
}

fn join_counts(groups: &[(String, usize)], limit: usize) -> String {
    let mut parts: Vec<String> = groups
        .iter()
        .take(limit)
        .map(|(key, count)| format!("{key} {count}"))
        .collect();
    if groups.len() > limit {
        parts.push(format!("+{} more", groups.len() - limit));
    }
    parts.join(", ")
}

/// Selector and listing name of a rule source.
#[must_use]
pub(crate) fn source_name(source: RuleSource) -> &'static str {
    match source {
        RuleSource::User => "user",
        RuleSource::Coordinator => "coordinator",
        RuleSource::Agent => "agent",
        RuleSource::Import => "import",
        RuleSource::Correction => "correction",
    }
}

/// Parses a source name; `imported` is accepted for `import`.
pub(crate) fn parse_rule_source(raw: &str) -> Result<RuleSource, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "user" => Ok(RuleSource::User),
        "coordinator" => Ok(RuleSource::Coordinator),
        "agent" => Ok(RuleSource::Agent),
        "import" | "imported" => Ok(RuleSource::Import),
        "correction" => Ok(RuleSource::Correction),
        other => Err(format!(
            "source must be import, agent, coordinator, user or correction, got {other:?}"
        )),
    }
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
