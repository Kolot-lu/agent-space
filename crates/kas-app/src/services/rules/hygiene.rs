//! Duplicate/conflict check and staleness listing for project rules.

use super::RulesService;
use super::files::{RepoTracked, glob_hits_tracked, tracked_has};
use super::types::{RuleInput, RulePairIssue, RuleView};
use crate::AppResult;
use crate::services::lookup::load_project;
use kas_domain::{
    CHECK_ISSUE_CAP, MemoryRecordId, PlanNodeId, Project, ProjectId, RecordStatus, RuleIssue,
    RuleIssueKind, RuleScope, STALE_WEEKS, StaleReason, StaleRule, classify_pair,
};
use std::collections::HashSet;
use time::{Duration, OffsetDateTime};

/// Maximum conflict pairs kept from one listing.
const CONFLICT_PAIR_CAP: usize = 50;

impl RulesService {
    /// Duplicate and conflict hits against Active and Proposed rules of `project`.
    ///
    /// `exclude` skips that record (the rule being added). Results are Conflict first, then
    /// similarity descending, at most [`CHECK_ISSUE_CAP`].
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] for an unknown project, or port failures.
    pub async fn check(
        &self,
        project: ProjectId,
        input: &RuleInput,
        exclude: Option<MemoryRecordId>,
    ) -> AppResult<Vec<RuleIssue>> {
        load_project(&self.deps, project).await?;
        let views = self
            .views_for(project, &[RecordStatus::Active, RecordStatus::Proposed])
            .await?;
        let text = rule_text(&input.title, &input.body);
        let mut issues = Vec::new();
        for view in views {
            if exclude == Some(view.record.id()) {
                continue;
            }
            let other = rule_text(view.record.title(), view.record.body());
            if let Some((kind, similarity)) =
                classify_pair(&text, &input.scope, &other, view.meta.scope())
            {
                issues.push(RuleIssue {
                    kind,
                    other: view.record.id(),
                    other_title: view.record.title().to_owned(),
                    similarity,
                });
            }
        }
        issues.sort_by(|left, right| {
            hygiene_order(left.kind, left.similarity, right.kind, right.similarity)
        });
        issues.truncate(CHECK_ISSUE_CAP);
        Ok(issues)
    }

    /// Active rules that look unused, unconfirmed, or point at gone files or modules.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] for an unknown project, or port failures.
    pub async fn stale(&self, project: ProjectId) -> AppResult<Vec<StaleRule>> {
        let now = self.deps.clock.now();
        let views = self.views_for(project, &[RecordStatus::Active]).await?;
        let (loaded, repos) = self.all_repo_files(project).await?;
        let tracked = (!repos.is_empty()).then_some(repos.as_slice());
        let nodes = match self.plans.as_deref() {
            Some(plans) => Some(
                plans
                    .nodes(project)
                    .await?
                    .into_iter()
                    .map(|node| node.id())
                    .collect::<HashSet<_>>(),
            ),
            None => None,
        };
        let mut rows = Vec::new();
        for view in views {
            let reasons = stale_reasons(&view, now, &loaded, tracked, nodes.as_ref());
            if reasons.is_empty() {
                continue;
            }
            rows.push((
                view.record.created_at(),
                StaleRule {
                    id: view.record.id(),
                    title: view.record.title().to_owned(),
                    reasons,
                },
            ));
        }
        rows.sort_by_key(|(created, _)| *created);
        Ok(rows.into_iter().map(|(_, rule)| rule).collect())
    }

    /// Pairwise duplicate and conflict hits among Active rules of `project`.
    ///
    /// Conflict pairs come first, then similarity descending, at most 50.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] for an unknown project, or port failures.
    pub async fn conflicts(&self, project: ProjectId) -> AppResult<Vec<RulePairIssue>> {
        load_project(&self.deps, project).await?;
        let views = self.views_for(project, &[RecordStatus::Active]).await?;
        let mut pairs = Vec::new();
        for (index, left) in views.iter().enumerate() {
            for right in views.iter().skip(index + 1) {
                if let Some(issue) = pair_issue(left, right) {
                    pairs.push(issue);
                }
            }
        }
        pairs.sort_by(|left, right| {
            hygiene_order(left.kind, left.similarity, right.kind, right.similarity)
        });
        pairs.truncate(CONFLICT_PAIR_CAP);
        Ok(pairs)
    }
}

fn pair_issue(left: &RuleView, right: &RuleView) -> Option<RulePairIssue> {
    let left_text = rule_text(left.record.title(), left.record.body());
    let right_text = rule_text(right.record.title(), right.record.body());
    let (kind, similarity) = classify_pair(
        &left_text,
        left.meta.scope(),
        &right_text,
        right.meta.scope(),
    )?;
    Some(RulePairIssue {
        kind,
        a: left.clone(),
        b: right.clone(),
        similarity,
    })
}

fn hygiene_order(
    left_kind: RuleIssueKind,
    left_similarity: f64,
    right_kind: RuleIssueKind,
    right_similarity: f64,
) -> std::cmp::Ordering {
    kind_rank(left_kind)
        .cmp(&kind_rank(right_kind))
        .then_with(|| right_similarity.total_cmp(&left_similarity))
}

fn stale_reasons(
    view: &super::types::RuleView,
    now: OffsetDateTime,
    project: &Project,
    tracked: Option<&[RepoTracked]>,
    nodes: Option<&HashSet<PlanNodeId>>,
) -> Vec<StaleReason> {
    let mut reasons = Vec::new();
    let created = view.record.created_at();
    if let Some(weeks) = weeks_if_stale(now, view.meta.last_matched_at().unwrap_or(created)) {
        reasons.push(StaleReason::Unmatched { weeks });
    }
    if let Some(weeks) = weeks_if_stale(now, view.meta.last_confirmed_at().unwrap_or(created)) {
        reasons.push(StaleReason::Unconfirmed { weeks });
    }
    if let RuleScope::Glob(glob) = view.meta.scope()
        && let Some(files) = tracked
        && !glob_hits_tracked(project, glob, files)
    {
        reasons.push(StaleReason::DeadGlob(glob.as_str().to_owned()));
    }
    if let RuleScope::Module(id) = view.meta.scope()
        && let Some(live) = nodes
        && !live.contains(id)
    {
        reasons.push(StaleReason::MissingModule(*id));
    }
    if let Some(files) = tracked {
        for check in view.meta.enforced_by() {
            if let Some(path) = check.path()
                && !tracked_has(project, files, path)
            {
                reasons.push(StaleReason::DeadCheck(check.reference.clone()));
            }
        }
    }
    reasons
}

fn weeks_if_stale(now: OffsetDateTime, then: OffsetDateTime) -> Option<u32> {
    if now <= then {
        return None;
    }
    let age = now - then;
    if age <= Duration::weeks(i64::from(STALE_WEEKS)) {
        return None;
    }
    u32::try_from(age.whole_weeks()).ok()
}

/// Title and body without an import `Source:` line, which every rule of a file shares.
fn rule_text(title: &str, body: &str) -> String {
    format!("{title} {}", kas_domain::without_import_source(body))
}

fn kind_rank(kind: RuleIssueKind) -> u8 {
    match kind {
        RuleIssueKind::Conflict => 0,
        RuleIssueKind::Duplicate => 1,
    }
}
