//! Turns repository findings into onboarding changeset items.

use super::icon::icon_item;
use super::rules_sync::{KnownRules, RulePlan, plan_rules};
use super::secrets_offer::offer_secrets;
use crate::ports::RepoFiles;
use kas_domain::{
    ChangeKind, MemoryRecordId, Project, RepoFindings, RepoId, RuleFileFound, RuleInput, Secret,
    split_rules,
};
use std::path::Path;

const RULE_FILE_MAX_BYTES: u64 = 256 * 1024;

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
        let Some(repo) = project.repos().iter().find(|repo| repo.id() == *repo_id) else {
            continue;
        };
        read_rules(files, repo.path(), &found.rule_files, &mut candidates).await;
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

async fn read_rules(
    files: &dyn RepoFiles,
    root: &Path,
    rule_files: &[RuleFileFound],
    out: &mut Vec<RuleInput>,
) {
    for file in rule_files {
        let Some(format) = file.format else {
            continue;
        };
        let path = file.path.to_string_lossy().replace('\\', "/");
        let Ok(Some(text)) = files.read(root, &path, RULE_FILE_MAX_BYTES).await else {
            continue;
        };
        out.extend(
            split_rules(format, &text)
                .into_iter()
                .map(|candidate| RuleInput {
                    title: candidate.title,
                    body: candidate.body,
                    scope: candidate.scope,
                    tags: candidate.tags,
                    reason: None,
                }),
        );
    }
}
