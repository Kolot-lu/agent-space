//! First-prompt context lines: `Repos:` for two or more checkouts, `Read-only:` for snapshots.

use kas_domain::{AgentWorkspace, Project, RepoId, RoleName};

/// Formats `Repos: backend → <path> (cwd), frontend → <path>` when the agent has 2+ checkouts.
#[must_use]
pub(super) fn repos_line(project: &Project, workspace: &AgentWorkspace) -> Option<String> {
    let checkouts = workspace.checkouts();
    if checkouts.len() < 2 {
        return None;
    }
    let cwd = workspace.cwd();
    let parts: Vec<String> = checkouts
        .iter()
        .map(|checkout| {
            let name = project
                .repos()
                .iter()
                .find(|repo| repo.id() == checkout.repo)
                .map_or("repo", |repo| repo.name().as_str());
            let path = checkout.path.display();
            if checkout.path == cwd {
                format!("{name} → {path} (cwd)")
            } else {
                format!("{name} → {path}")
            }
        })
        .collect();
    Some(format!("Repos: {}", parts.join(", ")))
}

/// Formats `Read-only: shared → <path> (do not edit; changes there are never merged)` for the
/// agent's snapshots. An in-place agent gets a line saying its read repos are not available.
#[must_use]
pub(super) fn read_only_line(
    project: &Project,
    workspace: &AgentWorkspace,
    role: &RoleName,
) -> Option<String> {
    let snapshots = workspace.read_only_checkouts();
    if matches!(workspace, AgentWorkspace::InPlace { .. }) {
        let names: Vec<&str> = project
            .read_repos_for_role(role)
            .iter()
            .map(|repo| repo.name().as_str())
            .collect();
        if names.is_empty() {
            return None;
        }
        return Some(format!(
            "Read-only repos not available (in-place isolation): {}",
            names.join(", ")
        ));
    }
    if snapshots.is_empty() {
        return None;
    }
    let parts: Vec<String> = snapshots
        .iter()
        .map(|snapshot| {
            let name = repo_label(project, snapshot.repo);
            format!("{name} → {}", snapshot.path.display())
        })
        .collect();
    Some(format!(
        "Read-only: {} (do not edit; changes there are never merged)",
        parts.join(", ")
    ))
}

fn repo_label(project: &Project, repo: RepoId) -> &str {
    project
        .repos()
        .iter()
        .find(|item| item.id() == repo)
        .map_or("repo", |item| item.name().as_str())
}

/// Prefixes `text` with the context lines that are present.
#[must_use]
pub(super) fn with_repos_line(lines: &[Option<String>], text: String) -> String {
    let head: Vec<&str> = lines.iter().flatten().map(String::as_str).collect();
    if head.is_empty() {
        return text;
    }
    let head = head.join("\n");
    if text.is_empty() {
        head
    } else {
        format!("{head}\n\n{text}")
    }
}
