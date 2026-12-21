//! First-prompt `Repos:` line for agents that hold two or more checkouts.

use kas_domain::{AgentWorkspace, Project};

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

/// Prefixes `text` with the Repos line when `line` is present.
#[must_use]
pub(super) fn with_repos_line(line: Option<String>, text: String) -> String {
    match line {
        Some(line) if text.is_empty() => line,
        Some(line) => format!("{line}\n\n{text}"),
        None => text,
    }
}
