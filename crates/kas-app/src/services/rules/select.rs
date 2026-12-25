//! Bulk review: pick proposals by selector, then apply decisions in one batch.

use super::RulesService;
use super::review::{RuleDecision, RuleReview, RuleReviewResult};
use super::types::{RuleFilter, RuleView};
use crate::{AppError, AppResult};
use kas_domain::{MemoryRecordId, ProjectId, RecordStatus, RuleScope, RuleSource};
use std::collections::HashMap;

/// Which proposals a selector matches. Every set field must match; `all` matches every proposal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuleSelector {
    /// Who proposed or imported the rule.
    pub source: Option<RuleSource>,
    /// The rule must carry this tag.
    pub tag: Option<String>,
    /// Exact scope.
    pub scope: Option<RuleScope>,
    /// Match every proposal (still narrowed by the other fields).
    pub all: bool,
}

impl RuleSelector {
    /// True when no field narrows the match and `all` is not set.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self.all && self.source.is_none() && self.tag.is_none() && self.scope.is_none()
    }

    /// True when `view` satisfies every set field.
    #[must_use]
    pub fn matches(&self, view: &RuleView) -> bool {
        self.source
            .is_none_or(|source| view.meta.source() == source)
            && self
                .tag
                .as_ref()
                .is_none_or(|tag| view.record.tags().iter().any(|seen| seen == tag))
            && self
                .scope
                .as_ref()
                .is_none_or(|scope| view.meta.scope() == scope)
    }
}

/// One decision applied to every proposal a selector matches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleSelection {
    /// Which proposals.
    pub selector: RuleSelector,
    /// Approve or reject them.
    pub decision: RuleDecision,
    /// Why, shown in the feed and on each proposal's message.
    pub reason: Option<String>,
}

impl RulesService {
    /// Resolves `selections` against the open proposals, lets `explicit` decisions override them
    /// (a later selection overrides an earlier one), then applies the batch.
    ///
    /// # Errors
    /// Returns [`AppError::Validation`] for an empty selector, a batch with nothing to decide or
    /// an oversized batch, [`AppError::NotFound`] for an unknown project. Per-rule failures are in
    /// the results.
    pub async fn review_selected(
        &self,
        project: ProjectId,
        selections: Vec<RuleSelection>,
        explicit: Vec<RuleReview>,
    ) -> AppResult<Vec<RuleReviewResult>> {
        if selections.iter().any(|item| item.selector.is_empty()) {
            return Err(AppError::Validation(
                "a selector needs source, tag, scope or all=true".into(),
            ));
        }
        let proposals = self
            .list(
                project,
                RuleFilter {
                    statuses: vec![RecordStatus::Proposed],
                    tag: None,
                    scope: None,
                },
            )
            .await?;
        let mut order: Vec<MemoryRecordId> = Vec::new();
        let mut chosen: HashMap<MemoryRecordId, RuleReview> = HashMap::new();
        let mut put = |review: RuleReview| {
            if chosen.insert(review.rule, review.clone()).is_none() {
                order.push(review.rule);
            }
        };
        for item in &selections {
            for view in proposals.iter().filter(|view| item.selector.matches(view)) {
                put(RuleReview {
                    rule: view.record.id(),
                    decision: item.decision,
                    reason: item.reason.clone(),
                });
            }
        }
        explicit.into_iter().for_each(&mut put);
        let reviews = order
            .into_iter()
            .filter_map(|id| chosen.remove(&id))
            .collect::<Vec<_>>();
        if reviews.is_empty() {
            return Err(AppError::Validation(
                "no open proposal matches the selectors".into(),
            ));
        }
        self.review_proposals(project, reviews).await
    }
}
