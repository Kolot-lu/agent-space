//! Compare onboarding rule candidates with the rules the project already has.

use crate::AppResult;
use crate::services::{RuleFilter, RuleInput, RulesService};
use kas_domain::{
    MemoryRecordId, ProjectId, RecordStatus, RuleSource, rule_dedupe_key, rule_title_key,
};
use std::collections::{HashMap, HashSet};

/// Imported proposals that may wait for the user at once.
pub(super) const RULE_CAP: usize = 100;

#[derive(Clone, Copy)]
struct TitleHit {
    id: MemoryRecordId,
    updatable: bool,
}

/// Keys of every stored rule of a project, in any status.
#[derive(Default)]
pub(super) struct KnownRules {
    full: HashSet<String>,
    titles: HashMap<String, TitleHit>,
    open_imports: usize,
}

impl KnownRules {
    /// Loads active, proposed, superseded and retired rules, so rejected rules never return.
    pub(super) async fn load(rules: &RulesService, project: ProjectId) -> AppResult<Self> {
        let views = rules
            .list(
                project,
                RuleFilter {
                    statuses: vec![
                        RecordStatus::Active,
                        RecordStatus::Proposed,
                        RecordStatus::Superseded,
                        RecordStatus::Retired,
                    ],
                    tag: None,
                    scope: None,
                },
            )
            .await?;
        let mut known = Self::default();
        for view in views {
            let scope = view.meta.scope();
            let title = view.record.title();
            known
                .full
                .insert(rule_dedupe_key(title, view.record.body(), scope));
            let updatable = view.record.status() == RecordStatus::Proposed
                && view.meta.source() == RuleSource::Import;
            if updatable {
                known.open_imports += 1;
            }
            let hit = TitleHit {
                id: view.record.id(),
                updatable,
            };
            known
                .titles
                .entry(rule_title_key(title, scope))
                .and_modify(|stored| {
                    if updatable && !stored.updatable {
                        *stored = hit;
                    }
                })
                .or_insert(hit);
        }
        Ok(known)
    }
}

/// What one onboarding run does with its rule candidates.
#[derive(Default)]
pub(super) struct RulePlan {
    /// New rules to propose.
    pub new: Vec<RuleInput>,
    /// Waiting imported proposals whose text changed in the file.
    pub updates: Vec<(MemoryRecordId, RuleInput)>,
    /// Candidates the project already has.
    pub kept: usize,
    /// New candidates left out because the review queue is full.
    pub capped: usize,
}

/// Same text and scope → kept; same title and scope on a waiting import → updated; else new.
pub(super) fn plan_rules(candidates: Vec<RuleInput>, known: &KnownRules) -> RulePlan {
    let room = RULE_CAP.saturating_sub(known.open_imports);
    let mut plan = RulePlan::default();
    let mut seen_titles = HashSet::new();
    let mut updated = HashSet::new();
    for input in candidates {
        let title_key = rule_title_key(&input.title, &input.scope);
        if !seen_titles.insert(title_key.clone()) {
            continue;
        }
        if known
            .full
            .contains(&rule_dedupe_key(&input.title, &input.body, &input.scope))
        {
            plan.kept += 1;
            continue;
        }
        match known.titles.get(&title_key) {
            Some(hit) if hit.updatable && updated.insert(hit.id) => {
                plan.updates.push((hit.id, input));
            }
            Some(_) => plan.kept += 1,
            None if plan.new.len() < room => plan.new.push(input),
            None => plan.capped += 1,
        }
    }
    plan
}
