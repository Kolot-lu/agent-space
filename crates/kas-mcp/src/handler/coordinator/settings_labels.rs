//! Short labels for changeset kinds, classes and item statuses.

use kas_domain::{ChangeClass, ChangeKind, ItemStatus};

pub(super) fn kind_label(kind: &ChangeKind) -> &'static str {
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
        ChangeKind::AddSkill { .. } => "add_skill",
        ChangeKind::SetSkillRoles { .. } => "set_skill_roles",
        ChangeKind::RemoveSkill { .. } => "remove_skill",
        ChangeKind::AttachSkill { .. } => "attach_skill",
        ChangeKind::SetSecretRoles { .. } => "set_secret_roles",
        ChangeKind::CopyAttachment { .. } => "copy_attachment",
        ChangeKind::SetRepoRoles { .. } => "set_repo_roles",
        ChangeKind::SetRepoAccess { .. } => "set_repo_access",
        ChangeKind::SetPrimaryRepo { .. } => "set_primary_repo",
        ChangeKind::SetProjectIcon { .. } => "set_project_icon",
        ChangeKind::ProposeSecret { .. } => "propose_secret",
        ChangeKind::ImportPlan { .. } => "import_plan",
    }
}

pub(super) fn class_label(class: ChangeClass) -> &'static str {
    match class {
        ChangeClass::Safe => "safe",
        ChangeClass::Sensitive => "sensitive",
    }
}

pub(super) fn copy_summary(kind: &ChangeKind) -> String {
    let ChangeKind::CopyAttachment {
        name,
        target,
        overwrite,
        ..
    } = kind
    else {
        return String::new();
    };
    let hidden = target
        .to_string_lossy()
        .split(['/', '\\'])
        .any(|part| part.starts_with('.'));
    format!(
        "Copy {name} into {}{}{}",
        target.display(),
        if *overwrite {
            " (overwrites files)"
        } else {
            ""
        },
        if hidden { " (hidden folder)" } else { "" }
    )
}

pub(super) fn status_label(status: &ItemStatus) -> String {
    match status {
        ItemStatus::Pending => "pending".into(),
        ItemStatus::Applied => "applied".into(),
        ItemStatus::Rejected => "rejected".into(),
        ItemStatus::Failed { error } => format!("failed: {error}"),
        ItemStatus::Undone => "undone".into(),
    }
}
