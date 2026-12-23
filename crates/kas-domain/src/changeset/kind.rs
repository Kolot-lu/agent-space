//! What a changeset item does, who proposed it, and whether it is safe.

use super::copy_target::{target_has_hidden_component, validate_copy_target};
use crate::{
    AgentId, AttachmentId, AutonomyMode, AutonomyPolicy, DomainError, McpServerInput,
    McpServerName, ModelChoice, RepoAccess, RepoId, RoleFilter, RoleName, RuleInput, SecretEnv,
    SecretId, SecretImportItem, SecretName, SkillInput, SkillName, TaskId,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub use super::copy_target::is_repo_relative_target;
/// Who proposed a changeset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChangeAuthor {
    /// The project owner.
    User,
    /// A coordinator or worker agent.
    Agent {
        /// Agent that proposed the change.
        agent: AgentId,
    },
    /// An external MCP client.
    Client {
        /// Display name of the client.
        name: String,
    },
    /// The daemon itself, for changesets it builds (onboarding).
    System,
}

/// Whether an item can apply immediately or waits for the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeClass {
    /// Applied at once and undoable.
    Safe,
    /// Stays pending until the user approves.
    Sensitive,
}

/// What one changeset item does. New kinds need a contract bump.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChangeKind {
    /// Role → provider/model override (`None` clears it). Safe.
    SetRoleModel {
        /// Role whose model is changed.
        role: RoleName,
        /// New choice, or `None` to clear the override.
        choice: Option<ModelChoice>,
    },
    /// A rule created as Proposed (never Active). Safe.
    ProposeRule {
        /// Title, body, scope and tags of the proposed rule.
        input: RuleInput,
    },
    /// Start or refresh code-map indexing for the project. Safe.
    StartIndexing,
    /// Import `.env` keys into the vault. Sensitive.
    ImportSecrets {
        /// Repository that holds the file.
        repo: RepoId,
        /// Path of the `.env` file relative to the repo root.
        relative: PathBuf,
        /// Environment label of the imported keys.
        env: SecretEnv,
        /// Key names and descriptions; values stay in the file.
        items: Vec<SecretImportItem>,
        /// Whether the source file is deleted after a successful import.
        delete_source: bool,
    },
    /// Change the autonomy policy. Sensitive when it raises the mode or any budget/limit.
    SetAutonomy {
        /// Replacement policy.
        policy: AutonomyPolicy,
    },
    /// Add an MCP server. Sensitive.
    AddMcpServer {
        /// Name, transport and roles of the new server.
        input: McpServerInput,
    },
    /// Enable or disable a stored MCP server. Enabling is Sensitive; disabling is Safe.
    SetMcpServerEnabled {
        /// Server name in the project.
        name: McpServerName,
        /// Target enabled flag.
        enabled: bool,
    },
    /// Change the role filter of a stored MCP server. Safe when `roles` ⊆ `from`.
    SetMcpServerRoles {
        /// Server name in the project.
        name: McpServerName,
        /// Roles stored when the item was proposed. Filled by the service.
        from: RoleFilter,
        /// Requested roles.
        roles: RoleFilter,
    },
    /// Remove a stored MCP server. Safe; undo re-adds it.
    RemoveMcpServer {
        /// Server name in the project.
        name: McpServerName,
    },
    /// Add a project skill from a folder, git URL or repo path. Sensitive.
    AddSkill {
        /// Name, source and roles of the new skill.
        input: SkillInput,
    },
    /// Change the role filter of a stored skill. Safe when `roles` ⊆ `from`.
    SetSkillRoles {
        /// Skill name in the project library.
        name: SkillName,
        /// Roles stored when the item was proposed. Filled by the service.
        from: RoleFilter,
        /// Requested roles.
        roles: RoleFilter,
    },
    /// Remove a stored project skill. Safe; undo re-adds it.
    RemoveSkill {
        /// Skill name in the project library.
        name: SkillName,
    },
    /// Attach an already approved skill to a task. Safe.
    AttachSkill {
        /// Task that receives the skill.
        task: TaskId,
        /// Skill name in the project or global library.
        skill: SkillName,
    },
    /// Change who may use a stored secret. Sensitive.
    SetSecretRoles {
        /// Secret whose grant is changed.
        secret: SecretId,
        /// Secret name at propose time.
        name: SecretName,
        /// Roles stored when the item was proposed. Filled by the service.
        from: RoleFilter,
        /// Requested roles.
        roles: RoleFilter,
    },
    /// Copy an unpacked attachment into a repo folder. Safe when the folder is new
    /// and no target component is hidden.
    CopyAttachment {
        /// Attachment whose unpacked tree is copied.
        attachment: AttachmentId,
        /// Attachment file name, used in labels.
        name: String,
        /// Repository that receives the copy.
        repo: RepoId,
        /// Destination folder relative to the repo root.
        target: PathBuf,
        /// When true, existing files under `target` may be replaced.
        overwrite: bool,
    },
    /// Change the roles assigned to a repository. Safe when `roles` ⊆ `from`.
    SetRepoRoles {
        /// Repository whose roles change.
        repo: RepoId,
        /// Repo name at propose time, used in labels.
        #[serde(default)]
        name: String,
        /// Roles stored when the item was proposed. Filled by the service.
        #[serde(default)]
        from: Vec<RoleName>,
        /// Requested roles.
        roles: Vec<RoleName>,
    },
    /// Change one role's access to a repository. Safe when the new access is narrower.
    SetRepoAccess {
        /// Repository whose access changes.
        repo: RepoId,
        /// Repo name at propose time, used in labels.
        #[serde(default)]
        name: String,
        /// Role whose access changes.
        role: RoleName,
        /// Access stored when the item was proposed. Filled by the service.
        #[serde(default)]
        from: RepoAccess,
        /// Requested access.
        access: RepoAccess,
    },
    /// Choose the project's primary repository. Sensitive.
    SetPrimaryRepo {
        /// Repository that becomes primary.
        repo: RepoId,
        /// Repo name at propose time, used in labels.
        #[serde(default)]
        name: String,
        /// Primary repo id when the item was proposed. Filled by the service.
        #[serde(default)]
        from: Option<RepoId>,
    },
}

impl ChangeKind {
    /// The only classification. `current` is the project's autonomy policy (for [`Self::SetAutonomy`]).
    #[must_use]
    pub fn class(&self, current: &AutonomyPolicy) -> ChangeClass {
        match self {
            Self::SetRoleModel { .. }
            | Self::ProposeRule { .. }
            | Self::StartIndexing
            | Self::SetMcpServerEnabled { enabled: false, .. }
            | Self::RemoveMcpServer { .. }
            | Self::RemoveSkill { .. }
            | Self::AttachSkill { .. } => ChangeClass::Safe,
            Self::ImportSecrets { .. }
            | Self::AddMcpServer { .. }
            | Self::SetMcpServerEnabled { enabled: true, .. }
            | Self::AddSkill { .. }
            | Self::SetSecretRoles { .. }
            | Self::SetPrimaryRepo { .. } => ChangeClass::Sensitive,
            Self::SetAutonomy { policy } => {
                if raises_autonomy(current, policy) {
                    ChangeClass::Sensitive
                } else {
                    ChangeClass::Safe
                }
            }
            Self::SetMcpServerRoles { from, roles, .. }
            | Self::SetSkillRoles { from, roles, .. } => roles_class(from, roles),
            Self::SetRepoRoles { from, roles, .. } => repo_roles_class(from, roles),
            Self::SetRepoAccess { from, access, .. } => {
                if access.is_narrower_than(*from) {
                    ChangeClass::Safe
                } else {
                    ChangeClass::Sensitive
                }
            }
            Self::CopyAttachment {
                overwrite, target, ..
            } => {
                if *overwrite || target_has_hidden_component(target) {
                    ChangeClass::Sensitive
                } else {
                    ChangeClass::Safe
                }
            }
        }
    }

    /// Rejects kinds whose fields cannot be stored (copy targets that leave the repo).
    ///
    /// # Errors
    /// [`DomainError::Invalid`] when a [`Self::CopyAttachment`] target is empty, absolute,
    /// has a drive prefix, contains `..`, or has a `.git` component.
    pub fn validate(&self) -> Result<(), DomainError> {
        match self {
            Self::CopyAttachment { target, .. } => validate_copy_target(target),
            _ => Ok(()),
        }
    }
}

fn roles_class(from: &RoleFilter, roles: &RoleFilter) -> ChangeClass {
    if roles.is_subset_of(from) {
        ChangeClass::Safe
    } else {
        ChangeClass::Sensitive
    }
}

fn repo_roles_class(from: &[RoleName], roles: &[RoleName]) -> ChangeClass {
    if roles.is_empty() {
        return ChangeClass::Safe;
    }
    if from.is_empty() {
        return ChangeClass::Sensitive;
    }
    roles_class(
        &RoleFilter::Roles(from.to_vec()),
        &RoleFilter::Roles(roles.to_vec()),
    )
}

fn raises_autonomy(current: &AutonomyPolicy, next: &AutonomyPolicy) -> bool {
    mode_rank(next.mode()) > mode_rank(current.mode())
        || cap_raised(current.budget().max_tokens, next.budget().max_tokens)
        || cap_raised(current.budget().max_minutes, next.budget().max_minutes)
        || next.max_consecutive_failures() > current.max_consecutive_failures()
}

fn mode_rank(mode: AutonomyMode) -> u8 {
    match mode {
        AutonomyMode::Manual => 0,
        AutonomyMode::Semi => 1,
        AutonomyMode::Auto => 2,
    }
}

/// `None` means unlimited, so `Some → None` is a raise and `None → Some` is a lower.
fn cap_raised<T: PartialOrd>(current: Option<T>, next: Option<T>) -> bool {
    match (current, next) {
        (Some(_), None) => true,
        (Some(old), Some(new)) => new > old,
        (None, _) => false,
    }
}
