//! Turns repository findings into onboarding changeset items.

use crate::ports::RepoFiles;
use kas_domain::{
    ChangeKind, EnvFileFound, Repo, RepoFindings, RepoId, RuleFileFound, RuleInput, SecretEnv,
    SecretImportItem, SecretName, split_rules,
};
use std::collections::HashSet;
use std::path::Path;

const RULE_FILE_MAX_BYTES: u64 = 256 * 1024;
const RULE_CAP: usize = 100;

/// Built onboarding items plus counts for the coordinator note.
pub(super) struct BuiltItems {
    pub kinds: Vec<ChangeKind>,
    pub rules: usize,
    pub secret_files: usize,
    pub dropped_keys: usize,
}

/// Builds `StartIndexing`, proposed rules and secret imports from successful findings.
pub(super) async fn build_items(
    files: &dyn RepoFiles,
    repos: &[Repo],
    findings: &[(RepoId, RepoFindings)],
) -> BuiltItems {
    let mut kinds = vec![ChangeKind::StartIndexing];
    let mut seen = HashSet::new();
    let mut dropped_keys = 0;
    for (repo_id, found) in findings {
        let Some(repo) = repos.iter().find(|repo| repo.id() == *repo_id) else {
            continue;
        };
        collect_rules(files, repo.path(), &found.rule_files, &mut seen, &mut kinds).await;
        dropped_keys += collect_secrets(*repo_id, &found.env_files, &mut kinds);
    }
    let rules = kinds
        .iter()
        .filter(|kind| matches!(kind, ChangeKind::ProposeRule { .. }))
        .count();
    let secret_files = kinds
        .iter()
        .filter(|kind| matches!(kind, ChangeKind::ImportSecrets { .. }))
        .count();
    BuiltItems {
        kinds,
        rules,
        secret_files,
        dropped_keys,
    }
}

async fn collect_rules(
    files: &dyn RepoFiles,
    root: &Path,
    rule_files: &[RuleFileFound],
    seen: &mut HashSet<String>,
    kinds: &mut Vec<ChangeKind>,
) {
    for file in rule_files {
        if kinds_rules(kinds) >= RULE_CAP {
            return;
        }
        let Some(format) = file.format else {
            continue;
        };
        let path = slash_path(&file.path);
        let Ok(Some(text)) = files.read(root, &path, RULE_FILE_MAX_BYTES).await else {
            continue;
        };
        for candidate in split_rules(format, &text) {
            if kinds_rules(kinds) >= RULE_CAP {
                return;
            }
            let key = candidate.title.to_lowercase();
            if !seen.insert(key) {
                continue;
            }
            kinds.push(ChangeKind::ProposeRule {
                input: RuleInput {
                    title: candidate.title,
                    body: candidate.body,
                    scope: candidate.scope,
                    tags: candidate.tags,
                    reason: None,
                },
            });
        }
    }
}

fn collect_secrets(repo: RepoId, env_files: &[EnvFileFound], kinds: &mut Vec<ChangeKind>) -> usize {
    let mut dropped: usize = 0;
    for file in env_files {
        if file.example {
            continue;
        }
        let Ok(env) = SecretEnv::new(file.env.clone()) else {
            continue;
        };
        let mut items = Vec::new();
        for key in &file.keys {
            match SecretName::new(key.clone()) {
                Ok(name) => items.push(SecretImportItem {
                    name,
                    description: String::new(),
                }),
                Err(_) => dropped = dropped.saturating_add(1),
            }
        }
        if items.is_empty() {
            continue;
        }
        kinds.push(ChangeKind::ImportSecrets {
            repo,
            relative: file.path.clone(),
            env,
            items,
            delete_source: false,
        });
    }
    dropped
}

fn kinds_rules(kinds: &[ChangeKind]) -> usize {
    kinds
        .iter()
        .filter(|kind| matches!(kind, ChangeKind::ProposeRule { .. }))
        .count()
}

fn slash_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}
