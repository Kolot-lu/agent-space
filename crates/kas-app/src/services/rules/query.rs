//! Rule list, target matching and confirmation.

use super::RulesService;
use super::types::{RuleFilter, RuleView};
use crate::AppResult;
use crate::services::lookup::load_project;
use kas_domain::{MemoryRecordId, ProjectId, RecordStatus, RuleScope, RuleTarget, rule_applies_in};

impl RulesService {
    /// Lists rules of `project`. Empty `filter.statuses` keeps Active rules only.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] for an unknown project, or port failures.
    pub async fn list(&self, project: ProjectId, filter: RuleFilter) -> AppResult<Vec<RuleView>> {
        load_project(&self.deps, project).await?;
        let active = [RecordStatus::Active];
        let statuses = if filter.statuses.is_empty() {
            active.as_slice()
        } else {
            filter.statuses.as_slice()
        };
        let mut views = self.views_for(project, statuses).await?;
        views.retain(|view| matches_filter(view, &filter));
        Ok(views)
    }

    /// Loads one rule of `project` in any status.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] when the project or rule is missing, or port failures.
    pub async fn get(&self, project: ProjectId, id: MemoryRecordId) -> AppResult<RuleView> {
        load_project(&self.deps, project).await?;
        let (record, meta) = self.load_rule(project, id).await?;
        Ok(RuleView { record, meta })
    }

    /// Active rules that apply to `target`, most specific first, newest first on ties.
    /// Sets `last_matched_at` on every returned rule in one batch of saves.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] for an unknown project, or port failures.
    pub async fn for_target(
        &self,
        project: ProjectId,
        target: &RuleTarget,
    ) -> AppResult<Vec<RuleView>> {
        let loaded = load_project(&self.deps, project).await?;
        let mut views = self.views_for(project, &[RecordStatus::Active]).await?;
        views.retain(|view| rule_applies_in(&loaded, view.meta.scope(), target));
        views.sort_by(rule_order);
        let now = self.deps.clock.now();
        for view in &mut views {
            view.meta.matched(now);
            self.rules.save(&view.meta).await?;
        }
        Ok(views)
    }

    /// Records that the rule was confirmed at the current clock time.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] when the rule is missing, or port failures.
    pub async fn confirm(&self, project: ProjectId, id: MemoryRecordId) -> AppResult<()> {
        load_project(&self.deps, project).await?;
        let (_, mut meta) = self.load_rule(project, id).await?;
        meta.confirm(self.deps.clock.now());
        self.rules.save(&meta).await?;
        self.publish(project);
        Ok(())
    }
}

fn matches_filter(view: &RuleView, filter: &RuleFilter) -> bool {
    if let Some(tag) = &filter.tag
        && !view.record.tags().iter().any(|seen| seen == tag)
    {
        return false;
    }
    if let Some(scope) = &filter.scope
        && view.meta.scope() != scope
    {
        return false;
    }
    true
}

fn rule_order(left: &RuleView, right: &RuleView) -> std::cmp::Ordering {
    specificity(left.meta.scope())
        .cmp(&specificity(right.meta.scope()))
        .then_with(|| right.record.created_at().cmp(&left.record.created_at()))
}

fn specificity(scope: &RuleScope) -> u8 {
    match scope {
        RuleScope::Glob(_) => 0,
        RuleScope::Module(_) => 1,
        RuleScope::Role(_) => 2,
        RuleScope::Project => 3,
    }
}
