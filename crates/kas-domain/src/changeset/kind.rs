//! What a changeset item does, who proposed it, and whether it is safe.

use crate::{
    AgentId, AutonomyMode, AutonomyPolicy, McpServerInput, McpServerName, ModelChoice, RepoId,
    RoleFilter, RoleName, RuleInput, SecretEnv, SecretImportItem,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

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
            | Self::RemoveMcpServer { .. } => ChangeClass::Safe,
            Self::ImportSecrets { .. } => ChangeClass::Sensitive,
            Self::SetAutonomy { policy } => {
                if raises_autonomy(current, policy) {
                    ChangeClass::Sensitive
                } else {
                    ChangeClass::Safe
                }
            }
            Self::AddMcpServer { .. } | Self::SetMcpServerEnabled { enabled: true, .. } => {
                ChangeClass::Sensitive
            }
            Self::SetMcpServerRoles { from, roles, .. } => {
                if roles.is_subset_of(from) {
                    ChangeClass::Safe
                } else {
                    ChangeClass::Sensitive
                }
            }
        }
    }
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
