//! One item inside a changeset, its status, and the data needed to undo it.

use super::kind::{ChangeClass, ChangeKind};
use crate::{
    AutonomyPolicy, McpServerConfig, McpServerName, MemoryRecordId, ModelChoice, PendingSecretId,
    PhaseId, PlanNodeId, ProjectIcon, RepoAccess, RepoId, RoleFilter, RoleName, SecretId, Skill,
    SkillId, SkillName, TaskId,
};
use serde::{Deserialize, Serialize};

/// Lifecycle of one changeset item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ItemStatus {
    /// Waiting to be applied or approved.
    Pending,
    /// Applied to the project.
    Applied,
    /// Rejected by the user.
    Rejected,
    /// Apply failed; the user may retry.
    Failed {
        /// Why the apply failed.
        error: String,
    },
    /// Previously applied, then reversed.
    Undone,
}

/// Data stored when an item is applied, used later by undo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UndoData {
    /// Restore the previous role model (`None` means there was no override).
    RoleModel {
        /// Role that was changed.
        role: RoleName,
        /// Choice before the change.
        previous: Option<ModelChoice>,
    },
    /// Retire the rule that this item proposed.
    RetireRule {
        /// Proposed rule to retire.
        rule: MemoryRecordId,
    },
    /// Restore the previous autonomy policy.
    Autonomy {
        /// Policy before the change.
        previous: AutonomyPolicy,
    },
    /// Delete secrets that this item imported. The source file is not restored.
    DeleteSecrets {
        /// Secrets created by the import.
        secrets: Vec<SecretId>,
    },
    /// Remove the MCP server that this item added.
    McpServerAdded {
        /// Server that was added.
        name: McpServerName,
    },
    /// Re-add the MCP server that this item removed.
    McpServerRemoved {
        /// Config stored before the remove.
        config: McpServerConfig,
    },
    /// Restore the previous enabled flag.
    McpServerEnabled {
        /// Server that was changed.
        name: McpServerName,
        /// Enabled flag before the change.
        previous: bool,
    },
    /// Restore the previous role filter.
    McpServerRoles {
        /// Server that was changed.
        name: McpServerName,
        /// Roles before the change.
        previous: RoleFilter,
    },
    /// Remove the skill that this item added.
    SkillAdded {
        /// Skill that was added.
        name: SkillName,
    },
    /// Re-add the skill that this item removed.
    SkillRemoved {
        /// Skill stored before the remove.
        skill: Skill,
    },
    /// Restore the previous role filter of a skill.
    SkillRoles {
        /// Skill that was changed.
        name: SkillName,
        /// Roles before the change.
        previous: RoleFilter,
    },
    /// Restore the previous skill list of a task.
    SkillAttached {
        /// Task whose attachments changed.
        task: TaskId,
        /// Skill ids before the attach.
        previous: Vec<SkillId>,
    },
    /// Restore the previous roles of a repository.
    RepoRoles {
        /// Repository that was changed.
        repo: RepoId,
        /// Roles before the change.
        previous: Vec<RoleName>,
    },
    /// Restore the previous access of one role to a repository.
    RepoAccess {
        /// Repository that was changed.
        repo: RepoId,
        /// Role whose access was changed.
        role: RoleName,
        /// Access before the change.
        previous: RepoAccess,
        /// Nobody had chosen an access: undo goes back to the default. Missing on stored
        /// items, where a previous `None` meant exactly that.
        #[serde(default)]
        was_default: Option<bool>,
    },
    /// Restore the icon the project had before this item set an image icon.
    ProjectIcon {
        /// Icon before the change.
        previous: ProjectIcon,
    },
    /// Put back the value a proposed secret replaced, kept in the vault under `saved`.
    SecretValue {
        /// Secret whose value was replaced.
        secret: SecretId,
        /// Vault slot that holds the previous value.
        saved: PendingSecretId,
    },
    /// Restore the previous primary repository.
    PrimaryRepo {
        /// Primary repo before the change, if the project had one.
        previous: Option<RepoId>,
    },
    /// Delete exactly what a plan import created.
    ImportedPlan {
        /// Nodes created by the import.
        nodes: Vec<PlanNodeId>,
        /// Phases created by the import.
        phases: Vec<PhaseId>,
        /// Tasks created by the import.
        tasks: Vec<TaskId>,
    },
}

/// One classified change inside a [`super::Changeset`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeItem {
    index: u16,
    kind: ChangeKind,
    class: ChangeClass,
    status: ItemStatus,
    undo: Option<UndoData>,
}

impl ChangeItem {
    pub(super) fn new(index: u16, kind: ChangeKind, class: ChangeClass) -> Self {
        Self {
            index,
            kind,
            class,
            status: ItemStatus::Pending,
            undo: None,
        }
    }

    /// Position of this item in the changeset, starting at 0.
    #[must_use]
    pub const fn index(&self) -> u16 {
        self.index
    }

    /// What this item does.
    #[must_use]
    pub fn kind(&self) -> &ChangeKind {
        &self.kind
    }

    /// Classification computed when the changeset was created.
    #[must_use]
    pub const fn class(&self) -> ChangeClass {
        self.class
    }

    /// Current lifecycle status.
    #[must_use]
    pub fn status(&self) -> &ItemStatus {
        &self.status
    }

    /// Undo payload filled when the item is applied.
    #[must_use]
    pub fn undo(&self) -> Option<&UndoData> {
        self.undo.as_ref()
    }

    pub(super) fn set_status(&mut self, status: ItemStatus) {
        self.status = status;
    }

    pub(super) fn set_undo(&mut self, undo: Option<UndoData>) {
        self.undo = undo;
    }
}
