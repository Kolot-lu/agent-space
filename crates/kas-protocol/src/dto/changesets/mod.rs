//! Settings changeset DTOs and re-exports of findings and settings views.

mod findings;
mod plan_import;
mod settings;
mod tooling;

pub use tooling::{
    EnvBindingDto, McpServerInputDto, McpTransportDto, RoleFilterDto, SkillInputDto, SkillSourceDto,
};

pub use plan_import::{ImportMismatchDto, ImportPlanSummaryDto};

pub use findings::{
    OnboardingEnvFileDto, OnboardingEnvSkipReasonDto, OnboardingFindingsDto, OnboardingIconDto,
    OnboardingIconFormatDto, OnboardingPlanFileDto, OnboardingRuleFileDto, OnboardingRunDto,
    OnboardingStackItemDto, OnboardingStackKindDto, RepoOnboardingFindingsDto,
};
pub use settings::{
    ChangesetBriefDto, ProjectSettingsDto, RepoSettingsViewDto, RoleModelSourceDto,
    RoleModelViewDto, RuleCountsDto, SecretNameViewDto, SettingsAutonomyDto, SettingsSectionDto,
};

use crate::dto::{AutonomyPolicy, EnvImportItemDto, ModelChoice, RuleInput, SecretScopeDto};
use crate::ids::{
    AgentId, AttachmentId, ChangesetId, ProjectId, RepoId, SecretId, TaskId, UnixMillis,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Who proposed a changeset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChangeAuthorDto {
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
    /// The daemon itself (onboarding).
    System,
}

/// What one changeset item does. Tagged like the domain `ChangeKind` serde shape.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChangeKindDto {
    /// Role → provider/model override (`None` clears it).
    SetRoleModel {
        /// Role whose model is changed.
        role: String,
        /// New choice, or `None` to clear the override.
        choice: Option<ModelChoice>,
    },
    /// A rule created as Proposed.
    ProposeRule {
        /// Title, body, scope and tags of the proposed rule.
        input: RuleInput,
    },
    /// Start or refresh code-map indexing for the project.
    StartIndexing,
    /// Import `.env` keys into the vault. Key names only.
    ImportSecrets {
        /// Repository that holds the file.
        repo: RepoId,
        /// Path of the `.env` file relative to the repo root.
        relative: String,
        /// Environment label of the imported keys.
        env: String,
        /// Key names and descriptions.
        items: Vec<EnvImportItemDto>,
        /// Whether the source file is deleted after a successful import.
        delete_source: bool,
    },
    /// Change the autonomy policy.
    SetAutonomy {
        /// Replacement policy.
        policy: AutonomyPolicy,
    },
    /// Add an MCP server. Bindings carry names or secret ids only.
    AddMcpServer {
        /// Name, transport and roles.
        input: McpServerInputDto,
    },
    /// Enable or disable a stored MCP server.
    SetMcpServerEnabled {
        /// Server name.
        name: String,
        /// Target enabled flag.
        enabled: bool,
    },
    /// Change the role filter of a stored MCP server. `from` may be omitted; the service fills it.
    SetMcpServerRoles {
        /// Server name.
        name: String,
        /// Roles at propose time, when already filled.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        from: Option<RoleFilterDto>,
        /// Requested roles.
        roles: RoleFilterDto,
    },
    /// Remove a stored MCP server.
    RemoveMcpServer {
        /// Server name.
        name: String,
    },
    /// Add a project skill.
    AddSkill {
        /// Name, source and roles.
        input: SkillInputDto,
    },
    /// Change the role filter of a stored skill. `from` may be omitted; the service fills it.
    SetSkillRoles {
        /// Skill name.
        name: String,
        /// Roles at propose time, when already filled.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        from: Option<RoleFilterDto>,
        /// Requested roles.
        roles: RoleFilterDto,
    },
    /// Remove a stored project skill.
    RemoveSkill {
        /// Skill name.
        name: String,
    },
    /// Attach an approved skill to a task.
    AttachSkill {
        /// Task that receives the skill.
        task: TaskId,
        /// Skill name.
        skill: String,
    },
    /// Change who may use a stored secret. `from` may be omitted; the service fills it.
    SetSecretRoles {
        /// Secret whose grant is changed.
        secret: SecretId,
        /// Secret name.
        name: String,
        /// Roles at propose time, when already filled.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        from: Option<RoleFilterDto>,
        /// Requested roles.
        roles: RoleFilterDto,
    },
    /// Copy an unpacked attachment into a repo folder.
    CopyAttachment {
        /// Attachment whose unpacked tree is copied.
        attachment: AttachmentId,
        /// Attachment file name, used in labels.
        name: String,
        /// Repository that receives the copy.
        repo: RepoId,
        /// Destination folder relative to the repo root.
        target: String,
        /// When true, existing files under `target` may be replaced.
        overwrite: bool,
    },
    /// Change one role's access to a repository. `from` may be omitted; the service fills it.
    SetRepoAccess {
        /// Repository whose access changes.
        repo: RepoId,
        /// Repo name, when already filled.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        #[ts(as = "Option<String>")]
        #[ts(optional)]
        name: String,
        /// Role whose access changes.
        role: String,
        /// Access at propose time, when already filled.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        from: Option<crate::dto::RepoAccess>,
        /// Requested access; with `reset`, the default filled by the service.
        access: crate::dto::RepoAccess,
        /// Forget the role's choice so the default applies.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(as = "Option<bool>")]
        #[ts(optional)]
        reset: bool,
    },
    /// Change the roles assigned to a repository. `from` may be omitted; the service fills it.
    SetRepoRoles {
        /// Repository whose roles change.
        repo: RepoId,
        /// Repo name, when already filled.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        #[ts(as = "Option<String>")]
        #[ts(optional)]
        name: String,
        /// Roles at propose time, when already filled.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        from: Option<Vec<String>>,
        /// Requested roles.
        roles: Vec<String>,
    },
    /// Use a PNG/JPEG file from a repository as the project icon (replaces only the default icon).
    SetProjectIcon {
        /// Repository that holds the image.
        repo: RepoId,
        /// Image path relative to the repo root.
        relative: String,
    },
    /// Choose the project's primary repository. `from` may be omitted; the service fills it.
    SetPrimaryRepo {
        /// Repository that becomes primary.
        repo: RepoId,
        /// Repo name, when already filled.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        #[ts(as = "Option<String>")]
        #[ts(optional)]
        name: String,
        /// Primary repo at propose time, when already filled.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        from: Option<RepoId>,
    },
    /// A secret an agent proposed. The value stays in the vault and is never sent.
    /// Read-only: proposing one through this type is rejected.
    ProposeSecret {
        /// Variable name.
        name: String,
        /// What the value is for.
        description: String,
        /// Project or one repository.
        scope: SecretScopeDto,
        /// Environment label.
        env: String,
        /// Secret whose value is replaced; absent for a new secret.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        existing: Option<SecretId>,
    },
    /// An existing plan loaded from markdown files (read-only summary).
    ImportPlan {
        /// Counts and mismatches.
        summary: ImportPlanSummaryDto,
    },
}

/// Lifecycle of one changeset item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ItemStatusDto {
    /// Waiting to be applied or approved.
    Pending,
    /// Applied to the project.
    Applied,
    /// Rejected by the user.
    Rejected,
    /// Apply failed; the user may retry.
    Failed,
    /// Previously applied, then reversed.
    Undone,
}

/// One classified change inside a [`ChangesetDto`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ChangeItemDto {
    /// Position of this item, starting at 0.
    pub index: u16,
    /// What this item does.
    pub kind: ChangeKindDto,
    /// Current lifecycle status.
    pub status: ItemStatusDto,
    /// Why apply failed, when [`ItemStatusDto::Failed`].
    pub error: Option<String>,
    /// Whether undo data is stored for this item.
    pub has_undo: bool,
}

/// A batch of settings changes as the UI reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ChangesetDto {
    /// Changeset id.
    pub id: ChangesetId,
    /// Owning project.
    pub project: ProjectId,
    /// Who proposed the batch.
    pub author: ChangeAuthorDto,
    /// Proposal reason.
    pub reason: String,
    /// When the changeset was created.
    pub created_at: UnixMillis,
    /// Items in index order.
    pub items: Vec<ChangeItemDto>,
}
