//! The coordinator note that follows an onboarding run. Names and counts only.

use kas_domain::{ChangeKind, Changeset, ChangesetId, Project, RepoFindings, RepoId};
use std::collections::HashMap;
use std::fmt::Write;

/// Facts the note reports.
#[derive(Default)]
pub(super) struct NoteFacts {
    pub id: Option<ChangesetId>,
    pub repos: usize,
    pub skipped: Vec<String>,
    pub rules_new: usize,
    pub rules_updated: usize,
    pub rules_kept: usize,
    pub rules_capped: usize,
    pub secret_files: usize,
    pub dropped_keys: usize,
    pub env_lines: Vec<String>,
    pub shared_keys: Option<String>,
    pub icon_lines: Vec<String>,
}

impl NoteFacts {
    /// Counts and per-file lines read back from a stored changeset and its findings.
    pub(super) fn from_stored(
        project: &Project,
        sheet: &Changeset,
        findings: &[(RepoId, RepoFindings)],
    ) -> Self {
        let mut facts = Self {
            id: Some(sheet.id()),
            repos: findings.len(),
            skipped: project
                .repos()
                .iter()
                .filter(|repo| !findings.iter().any(|(id, _)| *id == repo.id()))
                .map(|repo| repo.name().as_str().to_owned())
                .collect(),
            ..Self::default()
        };
        for item in sheet.items() {
            match item.kind() {
                ChangeKind::ProposeRule { .. } => facts.rules_new += 1,
                ChangeKind::ImportSecrets { .. } => facts.secret_files += 1,
                _ => {}
            }
        }
        facts.describe_files(project, sheet, findings);
        facts
    }

    /// Fills the `.env` and icon lines from findings and the changeset items.
    pub(super) fn describe_files(
        &mut self,
        project: &Project,
        sheet: &Changeset,
        findings: &[(RepoId, RepoFindings)],
    ) {
        let names: HashMap<RepoId, &str> = project
            .repos()
            .iter()
            .map(|item| (item.id(), item.name().as_str()))
            .collect();
        let label = |repo: RepoId| {
            names
                .get(&repo)
                .map_or_else(|| repo.to_string(), |name| (*name).to_owned())
        };
        self.shared_keys = super::shared_keys::shared_keys_line(findings, label);
        for (repo, found) in findings {
            for file in &found.env_files {
                let status = match file.skip_reason {
                    _ if file.offered => format!(
                        "{} keys offered for import, waiting for the user",
                        file.keys.len()
                    ),
                    Some(reason) => format!("not offered ({})", reason.label()),
                    None => "not offered".to_owned(),
                };
                self.env_lines.push(format!(
                    "{}:{} — {status}{}",
                    label(*repo),
                    file.path.display(),
                    empty_keys_suffix(&file.empty_keys)
                ));
            }
            for icon in found.icons.iter().filter(|icon| !icon.usable()) {
                self.icon_lines.push(format!(
                    "icon {}:{} found but not usable ({}; only PNG/JPEG)",
                    label(*repo),
                    icon.path.display(),
                    icon.format.as_str()
                ));
            }
        }
        let icon_set = sheet
            .items()
            .iter()
            .any(|item| matches!(item.kind(), ChangeKind::SetProjectIcon { .. }));
        if !icon_set {
            self.icon_lines.push(no_icon_line(project).to_owned());
        }
        for item in sheet.items() {
            if let ChangeKind::SetProjectIcon { repo, relative } = item.kind() {
                self.icon_lines.insert(
                    0,
                    format!(
                        "project icon set from {}:{} (the user can undo it; keep it, do not set an emoji)",
                        label(*repo),
                        relative.display()
                    ),
                );
            }
        }
    }
}

/// Headline, per-file lines and the onboarding checklist.
pub(super) fn coordinator_note(facts: &NoteFacts) -> String {
    let id = facts.id.map_or_else(String::new, |id| id.to_string());
    let mut text = format!(
        "onboarding {id}: {} repos ({} skipped), {} rules proposed, {} secret files waiting for approval — call get_onboarding_findings({id}) and propose roles, models and checks with propose_settings_change",
        facts.repos,
        facts.skipped.len(),
        facts.rules_new,
        facts.secret_files
    );
    if !facts.skipped.is_empty() {
        let _ = write!(text, ". skipped: {}", facts.skipped.join(", "));
    }
    if facts.rules_new > 0 {
        text.push_str(
            ". Rules are proposed one per rule-file section; approve or reject them with review_rule_proposals",
        );
    }
    if facts.rules_updated > 0 {
        let _ = write!(
            text,
            ". {} waiting rule proposals updated",
            facts.rules_updated
        );
    }
    if facts.rules_kept > 0 {
        let _ = write!(
            text,
            ". {} rules already known, not proposed again",
            facts.rules_kept
        );
    }
    if facts.rules_capped > 0 {
        let _ = write!(
            text,
            ". {} more rule sections not proposed (at most {} per run and {} waiting); run onboarding again after review to propose them",
            facts.rules_capped,
            super::rules_sync::RULE_RUN_CAP,
            super::rules_sync::RULE_CAP
        );
    }
    if facts.dropped_keys > 0 {
        let _ = write!(text, ". {} invalid secret keys dropped", facts.dropped_keys);
    }
    for line in facts
        .env_lines
        .iter()
        .map(|line| format!("env file {line}"))
    {
        let _ = write!(text, "\n- {line}");
    }
    if let Some(line) = &facts.shared_keys {
        let _ = write!(text, "\n- {line}");
    }
    for line in &facts.icon_lines {
        let _ = write!(text, "\n- {line}");
    }
    let _ = write!(
        text,
        "\n\n{}",
        crate::prompts::ONBOARDING.replace("<id>", &id)
    );
    text
}

/// `; 2 keys with empty values skipped (A, B)`, or empty when there are none. Names only.
fn empty_keys_suffix(keys: &[String]) -> String {
    const SHOWN: usize = 5;
    if keys.is_empty() {
        return String::new();
    }
    let mut names = keys
        .iter()
        .take(SHOWN)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if keys.len() > SHOWN {
        names.push_str(", …");
    }
    format!("; {} keys with empty values skipped ({names})", keys.len())
}

fn no_icon_line(project: &Project) -> &'static str {
    if !matches!(project.icon(), kas_domain::ProjectIcon::Monogram) {
        "project icon left as it is: the project already has its own icon"
    } else if !project.coordinator_can_edit_identity() {
        "project icon left as it is: the user turned off coordinator identity edits"
    } else {
        "no usable PNG/JPEG logo found in the repos: you may pick an emoji icon with update_project"
    }
}
