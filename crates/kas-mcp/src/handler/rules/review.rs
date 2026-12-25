//! `review_rule_proposals`: argument parsing, feed lines and the answer text.

use crate::handler::McpHandler;
use crate::tools::args::RuleDecisionArgs;
use kas_app::{RuleDecision, RuleReview, RuleReviewResult};
use kas_domain::{AgentId, MemoryRecordId, ProjectId};
use std::fmt::Write as _;
use std::str::FromStr;

/// Parses every decision first, so a typo rejects the whole call before anything changes.
pub(super) fn parse_reviews(args: Vec<RuleDecisionArgs>) -> Result<Vec<RuleReview>, String> {
    args.into_iter()
        .map(|item| {
            let decision = match item.decision.trim().to_ascii_lowercase().as_str() {
                "approve" => RuleDecision::Approve,
                "reject" => RuleDecision::Reject,
                other => {
                    return Err(format!("decision must be approve or reject, got {other:?}"));
                }
            };
            let rule = MemoryRecordId::from_str(item.rule_id.trim())
                .map_err(|_| format!("invalid rule id: {}", item.rule_id))?;
            Ok(RuleReview {
                rule,
                decision,
                reason: item.reason.filter(|reason| !reason.trim().is_empty()),
            })
        })
        .collect()
}

/// Posts one feed line per applied decision, authored by the coordinator.
pub(super) async fn post_feed_lines(
    handler: &McpHandler,
    project: ProjectId,
    coordinator: AgentId,
    results: &[RuleReviewResult],
) {
    let Some(reports) = handler.app.reports() else {
        return;
    };
    for line in results.iter().filter_map(RuleReviewResult::feed_line) {
        if let Err(err) = reports.post_status(project, coordinator, line).await {
            tracing::warn!(%project, %err, "rule review feed line failed");
        }
    }
}

/// `approved 2, rejected 1, failed 1` plus one line per rule.
pub(super) fn format_results(results: &[RuleReviewResult]) -> String {
    let count = |wanted: RuleDecision| {
        results
            .iter()
            .filter(|result| result.title.is_ok() && result.review.decision == wanted)
            .count()
    };
    let failed = results
        .iter()
        .filter(|result| result.title.is_err())
        .count();
    let mut text = format!(
        "approved {}, rejected {}, failed {failed}",
        count(RuleDecision::Approve),
        count(RuleDecision::Reject)
    );
    for result in results {
        let verb = match result.review.decision {
            RuleDecision::Approve => "approved",
            RuleDecision::Reject => "rejected",
        };
        let _ = match &result.title {
            Ok(title) => write!(text, "\n{} {verb}: {title}", result.review.rule),
            Err(err) => write!(text, "\n{} not {verb}: {err}", result.review.rule),
        };
    }
    text
}
