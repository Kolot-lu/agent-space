//! Turns repository findings into onboarding changeset items.

use super::icon::icon_item;
use super::rules_sync::{KnownRules, RulePlan, plan_rules, read_rules};
use super::secrets_offer::offer_secrets;
use crate::ports::RepoFiles;
use kas_domain::{ChangeKind, MemoryRecordId, Project, RepoFindings, RepoId, RuleInput, Secret};

/// What the project already has, so a re-run proposes only what is new.
pub(super) struct Known<'a> {
    /// Stored rules in any status.
    pub rules: &'a KnownRules,
    /// Secrets already in the vault.
    pub secrets: &'a [Secret],
}

/// Built onboarding items plus counts for the coordinator note.
pub(super) struct BuiltItems {
    pub kinds: Vec<ChangeKind>,
    pub updates: Vec<(MemoryRecordId, RuleInput)>,
    pub kept_rules: usize,
    pub capped_rules: usize,
    pub dropped_keys: usize,
}

/// Builds `StartIndexing`, new proposed rules, secret imports and the project icon.
///
/// Marks each `.env` file in `findings` as offered or skipped.
pub(super) async fn build_items(
    files: &dyn RepoFiles,
    project: &Project,
    findings: &mut [(RepoId, RepoFindings)],
    known: &Known<'_>,
) -> BuiltItems {
    let mut kinds = vec![ChangeKind::StartIndexing];
    let mut candidates = Vec::new();
    let mut dropped_keys: usize = 0;
    for (repo_id, found) in findings.iter_mut() {
        if !project.repos().iter().any(|repo| repo.id() == *repo_id) {
            continue;
        }
        read_rules(files, project, *repo_id, &found.rule_files, &mut candidates).await;
        dropped_keys = dropped_keys.saturating_add(offer_secrets(
            *repo_id,
            &mut found.env_files,
            known.secrets,
            &mut kinds,
        ));
    }
    let RulePlan {
        new,
        updates,
        kept,
        capped,
    } = plan_rules(candidates, known.rules);
    kinds.splice(
        1..1,
        new.into_iter()
            .map(|input| ChangeKind::ProposeRule { input }),
    );
    kinds.extend(icon_item(project, findings));
    BuiltItems {
        kinds,
        updates,
        kept_rules: kept,
        capped_rules: capped,
        dropped_keys,
    }
}
