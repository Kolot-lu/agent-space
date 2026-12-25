//! `review_rule_proposals`: argument parsing, the batch feed line and the answer text.

use crate::format::parse_rule_source;
use crate::handler::McpHandler;
use crate::tools::args::{RuleDecisionArgs, RuleSelectionArgs};
use kas_app::{RuleDecision, RuleReview, RuleReviewResult, RuleSelection, RuleSelector};
use kas_domain::{AgentId, MemoryRecordId, ProjectId, RuleScope};
use std::fmt::Write as _;
use std::str::FromStr;

/// Failures listed in the answer; the rest is only counted.
const FAILURES_SHOWN: usize = 20;
/// Longest reason kept in the feed line.
const REASON_MAX_CHARS: usize = 300;

fn parse_decision(raw: &str) -> Result<RuleDecision, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "approve" => Ok(RuleDecision::Approve),
        "reject" => Ok(RuleDecision::Reject),
        other => Err(format!("decision must be approve or reject, got {other:?}")),
    }
}

fn clean_reason(reason: Option<String>) -> Option<String> {
    reason.filter(|reason| !reason.trim().is_empty())
}

/// Parses every decision first, so a typo rejects the whole call before anything changes.
pub(super) fn parse_reviews(args: Vec<RuleDecisionArgs>) -> Result<Vec<RuleReview>, String> {
    args.into_iter()
        .map(|item| {
            let decision = parse_decision(&item.decision)?;
            let rule = MemoryRecordId::from_str(item.rule_id.trim())
                .map_err(|_| format!("invalid rule id: {}", item.rule_id))?;
            Ok(RuleReview {
                rule,
                decision,
                reason: clean_reason(item.reason),
            })
        })
        .collect()
}

/// Parses the selector decisions; an empty selector is refused by the service.
pub(super) fn parse_selections(args: Vec<RuleSelectionArgs>) -> Result<Vec<RuleSelection>, String> {
    args.into_iter()
        .map(|item| {
            let select = item.select;
            let source = select
                .source
                .as_deref()
                .map(parse_rule_source)
                .transpose()?;
            let scope = super::parse_scope(select.scope.as_deref())?;
            let tag = select
                .tag
                .map(|tag| tag.trim().to_owned())
                .filter(|tag| !tag.is_empty());
            Ok(RuleSelection {
                selector: RuleSelector {
                    source,
                    tag,
                    scope: scope.map(|scope: RuleScope| scope),
                    all: select.all,
                },
                decision: parse_decision(&item.decision)?,
                reason: clean_reason(item.reason),
            })
        })
        .collect()
}

/// Posts one feed line for the whole call, authored by the coordinator.
pub(super) async fn post_feed_line(
    handler: &McpHandler,
    project: ProjectId,
    coordinator: AgentId,
    results: &[RuleReviewResult],
) {
    let Some(line) = feed_line(results) else {
        return;
    };
    let Some(reports) = handler.app.reports() else {
        return;
    };
    if let Err(err) = reports.post_status(project, coordinator, line).await {
        tracing::warn!(%project, %err, "rule review feed line failed");
    }
}

/// One applied decision keeps its own line; a batch gets `Coordinator approved 2 and rejected 140 rules`.
fn feed_line(results: &[RuleReviewResult]) -> Option<String> {
    let mut applied = results.iter().filter(|result| result.title.is_ok());
    let first = applied.next()?;
    if applied.next().is_none() {
        return first.feed_line();
    }
    let approved = count_applied(results, RuleDecision::Approve);
    let rejected = count_applied(results, RuleDecision::Reject);
    let mut parts = Vec::new();
    if approved > 0 {
        parts.push(format!("approved {approved}"));
    }
    if rejected > 0 {
        parts.push(format!("rejected {rejected}"));
    }
    let mut line = format!("Coordinator {} rule proposals", parts.join(" and "));
    let mut reasons: Vec<&str> = results
        .iter()
        .filter(|result| result.title.is_ok())
        .filter_map(|result| result.review.reason.as_deref().map(str::trim))
        .filter(|reason| !reason.is_empty())
        .collect();
    reasons.sort_unstable();
    reasons.dedup();
    if let [reason] = reasons.as_slice() {
        line.push_str(": ");
        line.extend(reason.chars().take(REASON_MAX_CHARS));
    }
    Some(line)
}

fn count_applied(results: &[RuleReviewResult], wanted: RuleDecision) -> usize {
    results
        .iter()
        .filter(|result| result.title.is_ok() && result.review.decision == wanted)
        .count()
}

/// `approved 2, rejected 140, failed 1; batch <id> ...`, then one line per failure (at most 20).
pub(super) fn format_results(results: &[RuleReviewResult]) -> String {
    let failures: Vec<&RuleReviewResult> = results
        .iter()
        .filter(|result| result.title.is_err())
        .collect();
    let batch = results.first().map_or("-", |result| result.batch.as_str());
    let mut text = format!(
        "approved {}, rejected {}, failed {}; batch {batch} (the user can undo it in Rules)",
        count_applied(results, RuleDecision::Approve),
        count_applied(results, RuleDecision::Reject),
        failures.len()
    );
    for result in failures.iter().take(FAILURES_SHOWN) {
        let verb = match result.review.decision {
            RuleDecision::Approve => "approved",
            RuleDecision::Reject => "rejected",
        };
        if let Err(err) = &result.title {
            let _ = write!(text, "\n{} not {verb}: {err}", result.review.rule);
        }
    }
    if failures.len() > FAILURES_SHOWN {
        let _ = write!(
            text,
            "\n(+{} more failures)",
            failures.len() - FAILURES_SHOWN
        );
    }
    text
}
