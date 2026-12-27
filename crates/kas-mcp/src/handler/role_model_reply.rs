//! Short `set_role_model` replies: the changed role and its resolved model, no full table.

use crate::format::bad_args;
use crate::resolve::parse_role_name;
use kas_domain::{ModelChoice, Project, ProjectId, RoleName};
use rmcp::ErrorData as McpError;
use std::fmt::Write as _;

/// Roles named in `raw`: one name, or several separated by commas.
pub(super) fn parse_roles(raw: &str) -> Result<Vec<RoleName>, McpError> {
    let mut roles = Vec::new();
    for part in raw
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        let role = parse_role_name(part)?;
        if !roles.contains(&role) {
            roles.push(role);
        }
    }
    if roles.is_empty() {
        return Err(bad_args("role is required"));
    }
    Ok(roles)
}

/// `role <name> provider=… model=… [effort=…]` for the resolved model, plus notes when the
/// stored choice differs from `requested` in a way the caller should know about.
pub(super) fn role_lines(
    app: &crate::app::McpApp,
    project: ProjectId,
    role: &RoleName,
    requested: Option<&ModelChoice>,
) -> Vec<String> {
    let settings = app.settings();
    let for_coordinator = is_coordinator(role);
    let resolved = settings.resolve(for_coordinator, project, role, None);
    let stored = settings.role_override(project, role);
    let origin = if stored.is_some() {
        ""
    } else {
        " (no override; project default)"
    };
    let mut lines = vec![format!("role {role} {}{origin}", display_choice(&resolved))];
    if let (Some(asked), Some(saved)) = (requested, stored.as_ref()) {
        lines.extend(choice_notes(asked, saved));
    }
    lines
}

/// A reminder that a worker role without repository access still needs it, in a project that
/// has repositories.
pub(super) fn access_hint(project: &Project, role: &RoleName) -> Option<String> {
    let coordinator = is_coordinator(role);
    let has_access = project
        .repos()
        .iter()
        .any(|repo| repo.chosen_access(role).is_some());
    if coordinator || has_access || project.repos().is_empty() {
        return None;
    }
    Some(format!(
        "note: no repository access was chosen for role {role}, so it writes to the primary repo by default: propose `set_repo_access` for it with `propose_settings_change`"
    ))
}

fn is_coordinator(role: &RoleName) -> bool {
    role.as_str().eq_ignore_ascii_case("coordinator") || role.as_str().eq_ignore_ascii_case("lead")
}

/// Notes on what the settings service changed: a resolved alias or a dropped effort.
pub(super) fn choice_notes(requested: &ModelChoice, stored: &ModelChoice) -> Vec<String> {
    let mut notes = Vec::new();
    let shown = display_model(stored.model.as_str());
    if requested.model.as_str() != shown {
        notes.push(format!(
            "note: model `{}` saved as `{shown}`",
            requested.model
        ));
    }
    if let Some(effort) = &requested.reasoning_effort
        && stored.reasoning_effort.is_none()
    {
        notes.push(format!(
            "note: reasoning effort `{effort}` ignored: `{shown}` has no effort options"
        ));
    }
    notes
}

fn display_choice(choice: &ModelChoice) -> String {
    let mut text = format!(
        "provider={} model={}",
        choice.provider,
        display_model(choice.model.as_str())
    );
    if let Some(effort) = &choice.reasoning_effort {
        let _ = write!(text, " effort={effort}");
    }
    text
}

/// A model id as people read it: an empty option list (`default[]`) is left out.
fn display_model(id: &str) -> &str {
    id.strip_suffix("[]").unwrap_or(id)
}

#[cfg(test)]
mod tests {
    use super::display_model;

    #[test]
    fn empty_option_lists_are_hidden_and_real_options_kept() {
        assert_eq!(display_model("default[]"), "default");
        assert_eq!(display_model("opus"), "opus");
        assert_eq!(display_model("grok[fast=true]"), "grok[fast=true]");
    }
}
