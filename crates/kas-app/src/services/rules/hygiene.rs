//! Duplicate/conflict check and staleness listing for project rules.

use super::RulesService;
use super::types::RuleInput;
use crate::AppResult;
use crate::services::lookup::load_project;
use kas_domain::{
    BlobHash, CHECK_ISSUE_CAP, MemoryRecordId, PlanNodeId, ProjectId, RecordStatus, RuleIssue,
    RuleIssueKind, RuleScope, STALE_WEEKS, StaleReason, StaleRule, classify_pair,
};
use std::collections::HashSet;
use time::{Duration, OffsetDateTime};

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
        issues.sort_by(issue_order);
        issues.truncate(CHECK_ISSUE_CAP);
        Ok(issues)
    }

    /// Active rules that look unused, unconfirmed, or point at gone files or modules.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] for an unknown project, or port failures.
    pub async fn stale(&self, project: ProjectId) -> AppResult<Vec<StaleRule>> {
        let loaded = load_project(&self.deps, project).await?;
        let now = self.deps.clock.now();
        let views = self.views_for(project, &[RecordStatus::Active]).await?;
        let tracked = match loaded.repos().first() {
            Some(repo) => Some(self.memory.files.tracked(repo.path()).await?),
            None => None,
        };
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
            let reasons = stale_reasons(&view, now, tracked.as_deref(), nodes.as_ref());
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
}

fn stale_reasons(
    view: &super::types::RuleView,
    now: OffsetDateTime,
    tracked: Option<&[(String, BlobHash)]>,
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
        && !files.iter().any(|(path, _)| glob.matches(path))
    {
        reasons.push(StaleReason::DeadGlob(glob.as_str().to_owned()));
    }
    if let RuleScope::Module(id) = view.meta.scope()
        && let Some(live) = nodes
        && !live.contains(id)
    {
        reasons.push(StaleReason::MissingModule(*id));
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

fn rule_text(title: &str, body: &str) -> String {
    format!("{title} {body}")
}

fn issue_order(left: &RuleIssue, right: &RuleIssue) -> std::cmp::Ordering {
    kind_rank(left.kind)
        .cmp(&kind_rank(right.kind))
        .then_with(|| right.similarity.total_cmp(&left.similarity))
}

fn kind_rank(kind: RuleIssueKind) -> u8 {
    match kind {
        RuleIssueKind::Conflict => 0,
        RuleIssueKind::Duplicate => 1,
    }
}
