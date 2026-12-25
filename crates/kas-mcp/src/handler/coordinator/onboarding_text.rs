//! Compact text for onboarding findings and results.

use kas_domain::{ChangeKind, Changeset, EnvFileFound, Project, RepoFindings, RepoId};
use std::fmt::Write;

const FINDINGS_LINE_CAP: usize = 200;

/// Compact per-repo findings, capped at 200 lines.
pub(super) fn format_findings(findings: &[(RepoId, RepoFindings)], project: &Project) -> String {
    let mut lines = Vec::new();
    for (repo_id, found) in findings {
        let name = project
            .repos()
            .iter()
            .find(|repo| repo.id() == *repo_id)
            .map_or_else(
                || repo_id.to_string(),
                |repo| repo.name().as_str().to_owned(),
            );
        lines.push(format!("repo {name} (id {repo_id})"));
        for item in &found.stack {
            lines.push(format!(
                "stack: {:?} {}",
                item.kind,
                item.manifest.display()
            ));
        }
        for file in &found.rule_files {
            lines.push(format!("rule file: {}", file.path.display()));
        }
        for file in &found.env_files {
            let empty = if file.empty_keys.is_empty() {
                String::new()
            } else {
                format!(", {} empty values skipped", file.empty_keys.len())
            };
            lines.push(format!(
                "env file: {} ({} keys{empty}, env {}) {}",
                file.path.display(),
                file.keys.len(),
                file.env,
                env_status(file)
            ));
        }
        for icon in &found.icons {
            let usable = if icon.usable() {
                "usable"
            } else {
                "not usable, only PNG/JPEG"
            };
            lines.push(format!(
                "icon: {} ({}, {usable})",
                icon.path.display(),
                icon.format.as_str()
            ));
        }
        for config in &found.mcp_configs {
            lines.push(format!("mcp: {}", config.path.display()));
        }
        for skill in &found.skills {
            let label = skill.name.as_deref().unwrap_or("unnamed");
            lines.push(format!("skill: {label}"));
        }
        for plan in &found.plan_files {
            lines.push(format!("plan: {}", plan.path.display()));
        }
        for command in &found.commands {
            lines.push(format!("command: {}", command.command));
        }
        if found.truncated {
            lines.push("truncated: true".into());
        }
    }
    cap_lines(&lines)
}

/// Counts used in the `onboard_project` result line.
pub(super) fn onboard_counts(sheet: &Changeset) -> (usize, usize) {
    let mut rules = 0;
    let mut secrets = 0;
    for item in sheet.items() {
        match item.kind() {
            ChangeKind::ProposeRule { .. } => rules += 1,
            ChangeKind::ImportSecrets { .. } => secrets += 1,
            _ => {}
        }
    }
    (rules, secrets)
}

fn env_status(file: &EnvFileFound) -> String {
    match file.skip_reason {
        _ if file.offered => "offered for import (pending approval)".into(),
        Some(reason) => format!("not offered: {}", reason.label()),
        None => "not offered".into(),
    }
}

fn cap_lines(lines: &[String]) -> String {
    if lines.len() <= FINDINGS_LINE_CAP {
        return lines.join("\n");
    }
    let extra = lines.len() - FINDINGS_LINE_CAP;
    let mut text = lines[..FINDINGS_LINE_CAP].join("\n");
    let _ = write!(text, "\n… {extra} more");
    text
}
