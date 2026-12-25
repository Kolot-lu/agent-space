//! Compare onboarding rule candidates with the rules the project already has.

use crate::AppResult;
use crate::ports::RepoFiles;
use crate::services::{RuleFilter, RuleInput, RulesService};
use kas_domain::{
    MemoryRecordId, Project, ProjectId, RecordStatus, RepoId, RepoPath, RuleFileFound, RuleScope,
    RuleSource, format_repo_path, rule_dedupe_key, rule_import_source, rule_title_key,
    split_rule_file, without_import_source,
};
use std::collections::{HashMap, HashSet};

/// Imported proposals that may wait for the user at once. Section import yields a few rules
/// per file, so this is a safety net; a re-run proposes the rest once the queue drains.
pub(super) const RULE_CAP: usize = 300;
/// New proposals in one onboarding run, so the changeset stays under its 200-item limit.
pub(super) const RULE_RUN_CAP: usize = 150;
const RULE_FILE_MAX_BYTES: u64 = 256 * 1024;

/// Reads every detected rule file of one repo as section candidates.
///
/// Each body ends with `Source: <repo path> § <heading>`, the key of later re-runs.
pub(super) async fn read_rules(
    files: &dyn RepoFiles,
    project: &Project,
    repo: RepoId,
    rule_files: &[RuleFileFound],
    out: &mut Vec<RuleInput>,
) {
    let Some(root) = project.repos().iter().find(|item| item.id() == repo) else {
        return;
    };
    for file in rule_files {
        let Some(format) = file.format else {
            continue;
        };
        let path = file.path.to_string_lossy().replace('\\', "/");
        let Ok(Some(text)) = files.read(root.path(), &path, RULE_FILE_MAX_BYTES).await else {
            continue;
        };
        let source = format_repo_path(project, &RepoPath { repo, path });
        out.extend(
            split_rule_file(format, &source, &text)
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

/// Same text and scope, ignoring where it came from: one copy of a section found in two files.
fn content_key(title: &str, body: &str, scope: &RuleScope) -> String {
    rule_dedupe_key(title, without_import_source(body), scope)
}

/// Same file section and scope → the same rule, whatever its heading text says now.
fn section_key(title: &str, body: &str, scope: &RuleScope) -> String {
    match rule_import_source(body) {
        Some(source) => format!("{scope}\nsource:{source}"),
        None => rule_title_key(title, scope),
    }
}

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
                .insert(content_key(title, view.record.body(), scope));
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
                .entry(section_key(title, view.record.body(), scope))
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
    /// New candidates left out by the per-run or waiting-queue cap.
    pub capped: usize,
}

/// Same text and scope → kept; same section (or title) and scope on a waiting import →
/// updated; else new.
pub(super) fn plan_rules(candidates: Vec<RuleInput>, known: &KnownRules) -> RulePlan {
    let room = RULE_CAP
        .saturating_sub(known.open_imports)
        .min(RULE_RUN_CAP);
    let mut plan = RulePlan::default();
    let mut seen_titles = HashSet::new();
    let mut seen_content = HashSet::new();
    let mut updated = HashSet::new();
    for input in candidates {
        let title_key = section_key(&input.title, &input.body, &input.scope);
        if !seen_titles.insert(title_key.clone()) {
            continue;
        }
        let content = content_key(&input.title, &input.body, &input.scope);
        if known.full.contains(&content) || !seen_content.insert(content) {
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
