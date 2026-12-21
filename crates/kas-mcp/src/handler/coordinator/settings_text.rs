//! Compact text for settings, changesets and onboarding findings.

use kas_app::{MySettings, ProjectSettingsView, RoleModelSource, SecretNameView, SettingsSection};
use kas_domain::{
    ChangeAuthor, ChangeClass, ChangeKind, Changeset, ItemStatus, Project, RepoFindings, RepoId,
};
use std::fmt::Write;

const FINDINGS_LINE_CAP: usize = 200;

/// Parses the optional `get_project_settings` section name.
pub(super) fn parse_section(raw: Option<&str>) -> Result<SettingsSection, String> {
    match raw.unwrap_or("all").trim().to_ascii_lowercase().as_str() {
        "all" => Ok(SettingsSection::All),
        "roles" => Ok(SettingsSection::Roles),
        "autonomy" => Ok(SettingsSection::Autonomy),
        "rules" => Ok(SettingsSection::Rules),
        "secrets" => Ok(SettingsSection::Secrets),
        "repos" => Ok(SettingsSection::Repos),
        "changesets" => Ok(SettingsSection::Changesets),
        other => Err(format!(
            "unknown section `{other}` (expected all|roles|autonomy|rules|secrets|repos|changesets)"
        )),
    }
}

/// Formats a settings view as one line per fact. Secret values are never included.
pub(super) fn format_settings(view: &ProjectSettingsView, project: &Project) -> String {
    let mut lines = Vec::new();
    if let Some(roles) = &view.roles {
        for role in roles {
            lines.push(format_role(role));
        }
    }
    if let Some(snap) = &view.autonomy {
        lines.push(format!(
            "autonomy: {} {}",
            mode_label(snap.policy.mode()),
            state_label(&snap.state)
        ));
    }
    if let Some(rules) = view.rules {
        lines.push(format!(
            "rules: {} active, {} proposed",
            rules.active, rules.proposed
        ));
    }
    if let Some(secrets) = &view.secrets {
        for secret in secrets {
            lines.push(format_secret_line(secret, project));
        }
    }
    if let Some(repos) = &view.repos {
        for repo in repos {
            lines.push(format!("repo {}: {}", repo.name, repo.path.display()));
        }
    }
    if let Some(sheets) = &view.open_changesets {
        for sheet in sheets {
            lines.push(format!(
                "changeset {}: {} ({} applied, {} waiting)",
                sheet.id, sheet.reason, sheet.applied, sheet.pending
            ));
        }
    }
    if lines.is_empty() {
        "(no settings)".into()
    } else {
        lines.join("\n")
    }
}

/// Formats the worker's own settings.
pub(in crate::handler) fn format_my_settings(mine: &MySettings, project: &Project) -> String {
    let mut lines = Vec::new();
    if let Some(role) = &mine.role {
        lines.push(format!("role: {}", role.as_str()));
    }
    if let Some(model) = &mine.model {
        lines.push(format!(
            "model: {}/{}",
            model.provider.as_str(),
            model.model.as_str()
        ));
    }
    for title in &mine.rules {
        lines.push(format!("rule: {title}"));
    }
    for secret in &mine.secrets {
        lines.push(format_secret_line(secret, project));
    }
    if lines.is_empty() {
        "(no settings)".into()
    } else {
        lines.join("\n")
    }
}

/// One line per changeset item after propose or undo.
pub(super) fn format_item_results(sheet: &Changeset) -> String {
    sheet
        .items()
        .iter()
        .map(|item| match item.status() {
            ItemStatus::Applied => format!("{} applied", item.index()),
            ItemStatus::Pending => {
                format!("{} waiting for approval (sensitive)", item.index())
            }
            ItemStatus::Failed { error } => format!("{} failed: {error}", item.index()),
            ItemStatus::Rejected => format!("{} rejected", item.index()),
            ItemStatus::Undone => format!("{} undone", item.index()),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Reason, author and one status line per item.
pub(super) fn format_changeset(sheet: &Changeset) -> String {
    let mut lines = vec![
        format!("reason: {}", sheet.reason()),
        format!("author: {}", author_label(sheet.author())),
    ];
    for item in sheet.items() {
        lines.push(format!(
            "{} {} {} {}",
            item.index(),
            kind_label(item.kind()),
            class_label(item.class()),
            status_label(item.status())
        ));
    }
    lines.join("\n")
}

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
        lines.push(format!("repo {name}"));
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
            lines.push(format!(
                "env file: {} ({} keys)",
                file.path.display(),
                file.keys.len()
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

fn format_role(role: &kas_app::RoleModelView) -> String {
    let source = match role.source {
        RoleModelSource::Override => "override",
        RoleModelSource::Default => "default",
    };
    match &role.choice {
        Some(choice) => format!(
            "role {}: {}/{} ({source})",
            role.role.as_str(),
            choice.provider.as_str(),
            choice.model.as_str()
        ),
        None => format!("role {}: none ({source})", role.role.as_str()),
    }
}

fn format_secret_line(secret: &SecretNameView, project: &Project) -> String {
    let scope = match secret.repo {
        Some(id) => {
            let name = project
                .repos()
                .iter()
                .find(|repo| repo.id() == id)
                .map_or_else(|| id.to_string(), |repo| repo.name().as_str().to_owned());
            format!("repo {name}")
        }
        None => "project".into(),
    };
    format!(
        "secret {} ({scope}, env {})",
        secret.name.as_str(),
        secret.env.as_str()
    )
}

fn mode_label(mode: kas_domain::AutonomyMode) -> &'static str {
    match mode {
        kas_domain::AutonomyMode::Manual => "manual",
        kas_domain::AutonomyMode::Semi => "semi",
        kas_domain::AutonomyMode::Auto => "auto",
    }
}

fn state_label(state: &kas_domain::AutonomyState) -> String {
    match state {
        kas_domain::AutonomyState::Running { .. } => "running".into(),
        kas_domain::AutonomyState::Stopped { reason, .. } => {
            format!("stopped ({})", reason.describe())
        }
    }
}

fn author_label(author: &ChangeAuthor) -> String {
    match author {
        ChangeAuthor::User => "user".into(),
        ChangeAuthor::Agent { agent } => format!("agent {agent}"),
        ChangeAuthor::Client { name } => format!("client {name}"),
        ChangeAuthor::System => "system".into(),
    }
}

fn kind_label(kind: &ChangeKind) -> &'static str {
    match kind {
        ChangeKind::SetRoleModel { .. } => "set_role_model",
        ChangeKind::ProposeRule { .. } => "propose_rule",
        ChangeKind::StartIndexing => "start_indexing",
        ChangeKind::ImportSecrets { .. } => "import_secrets",
        ChangeKind::SetAutonomy { .. } => "set_autonomy",
        ChangeKind::AddMcpServer { .. } => "add_mcp_server",
        ChangeKind::SetMcpServerEnabled { .. } => "set_mcp_server_enabled",
        ChangeKind::SetMcpServerRoles { .. } => "set_mcp_server_roles",
        ChangeKind::RemoveMcpServer { .. } => "remove_mcp_server",
    }
}

fn class_label(class: ChangeClass) -> &'static str {
    match class {
        ChangeClass::Safe => "safe",
        ChangeClass::Sensitive => "sensitive",
    }
}

fn status_label(status: &ItemStatus) -> String {
    match status {
        ItemStatus::Pending => "pending".into(),
        ItemStatus::Applied => "applied".into(),
        ItemStatus::Rejected => "rejected".into(),
        ItemStatus::Failed { error } => format!("failed: {error}"),
        ItemStatus::Undone => "undone".into(),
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
