//! Coordinator decisions on rule proposals, and restoring a retired rule to Proposed.

use super::RulesService;
use super::types::RuleView;
use crate::services::lookup::load_project;
use crate::{AppError, AppResult};
use kas_domain::{MemoryRecordId, ProjectId, RecordStatus};

/// Most decisions in one review call.
const REVIEW_BATCH_MAX: usize = 1000;
/// Longest reason kept in a feed line or message.
const REASON_MAX_CHARS: usize = 300;

/// What the coordinator decided about one proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleDecision {
    /// Activate the proposal.
    Approve,
    /// Retire the proposal.
    Reject,
}

/// One decision on a proposed rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleReview {
    /// Proposed rule.
    pub rule: MemoryRecordId,
    /// Approve or reject.
    pub decision: RuleDecision,
    /// Why, shown in the feed and on the proposal's message.
    pub reason: Option<String>,
}

/// Outcome of one decision: the rule title on success, else the error text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleReviewResult {
    /// The decision as asked.
    pub review: RuleReview,
    /// Rule title when the decision was applied.
    pub title: Result<String, String>,
    /// Id of the batch this call recorded, for undo.
    pub batch: String,
}

impl RuleReviewResult {
    /// Feed line for an applied decision, such as `Coordinator rejected rule "X": reason`.
    #[must_use]
    pub fn feed_line(&self) -> Option<String> {
        let title = self.title.as_ref().ok()?;
        Some(decision_line(&self.review, title))
    }
}

impl RulesService {
    /// Applies the coordinator's decisions one by one; a failed one does not stop the rest.
    ///
    /// # Errors
    /// Returns [`AppError::Validation`] for an empty or oversized batch, or
    /// [`AppError::NotFound`] for an unknown project. Per-rule failures are in the results.
    pub async fn review_proposals(
        &self,
        project: ProjectId,
        reviews: Vec<RuleReview>,
    ) -> AppResult<Vec<RuleReviewResult>> {
        load_project(&self.deps, project).await?;
        if reviews.is_empty() || reviews.len() > REVIEW_BATCH_MAX {
            return Err(AppError::Validation(format!(
                "review between 1 and {REVIEW_BATCH_MAX} rule proposals at once"
            )));
        }
        let batch = self.deps.ids.next_uuid().to_string();
        let mut results = Vec::with_capacity(reviews.len());
        for review in reviews {
            let title = self
                .review_one(project, &review)
                .await
                .map_err(|err| err.to_string());
            results.push(RuleReviewResult {
                review,
                title,
                batch: batch.clone(),
            });
        }
        self.record_batch(project, &batch, &results).await?;
        Ok(results)
    }

    /// Puts a retired rule (rejected, or approved and later retired) back to Proposed.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the rule is missing, [`AppError::Domain`] when it is
    /// not retired, or port failures.
    pub async fn restore(&self, project: ProjectId, id: MemoryRecordId) -> AppResult<RuleView> {
        load_project(&self.deps, project).await?;
        let (mut record, meta) = self.load_rule(project, id).await?;
        record.reopen()?;
        self.persist_record(&record).await?;
        self.publish(project);
        Ok(RuleView { record, meta })
    }

    async fn review_one(&self, project: ProjectId, review: &RuleReview) -> AppResult<String> {
        let (record, _) = self.load_rule(project, review.rule).await?;
        if record.status() != RecordStatus::Proposed {
            return Err(AppError::Validation("rule is no longer proposed".into()));
        }
        match review.decision {
            RuleDecision::Approve => {
                self.approve(project, review.rule, None).await?;
            }
            RuleDecision::Reject => {
                self.reject(project, review.rule, review.reason.clone())
                    .await?;
            }
        }
        let title = record.title().to_owned();
        self.note_decision(project, review.rule, &decision_line(review, &title))
            .await?;
        Ok(title)
    }
}

fn decision_line(review: &RuleReview, title: &str) -> String {
    let verb = match review.decision {
        RuleDecision::Approve => "approved",
        RuleDecision::Reject => "rejected",
    };
    let mut line = format!("Coordinator {verb} rule \"{title}\"");
    if let Some(reason) = review.reason.as_deref().map(str::trim)
        && !reason.is_empty()
    {
        line.push_str(": ");
        line.extend(reason.chars().take(REASON_MAX_CHARS));
    }
    line
}
