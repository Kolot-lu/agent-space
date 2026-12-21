//! MCP-server changeset DTOs. Env and header values are never included.

use crate::ids::SecretId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Role filter as the UI reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RoleFilterDto {
    /// Every role.
    All,
    /// An explicit non-empty list.
    Roles {
        /// Role names.
        roles: Vec<String>,
    },
}

/// One env or header binding without a value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EnvBindingDto {
    /// Env or header name.
    pub name: String,
    /// Vault secret id when the binding is a secret. Omitted for a plain flag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub secret: Option<SecretId>,
    /// Vault secret name when known. Never a value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub secret_name: Option<String>,
}

/// MCP transport without secret values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum McpTransportDto {
    /// Local process.
    Stdio {
        /// Executable.
        command: String,
        /// Arguments.
        args: Vec<String>,
        /// Env names.
        env: Vec<EnvBindingDto>,
    },
    /// Remote HTTP endpoint.
    Http {
        /// URL.
        url: String,
        /// Header names.
        headers: Vec<EnvBindingDto>,
    },
}

/// Fields needed to add an MCP server. Bindings carry names or secret ids only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct McpServerInputDto {
    /// Server name.
    pub name: String,
    /// Transport.
    pub transport: McpTransportDto,
    /// Role filter.
    pub roles: RoleFilterDto,
}

/// Where a skill's files come from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SkillSourceDto {
    /// Copied from a local folder.
    Folder {
        /// Source folder path.
        path: String,
    },
    /// Cloned from a git URL.
    Git {
        /// Repository URL.
        url: String,
        /// Optional revision.
        rev: Option<String>,
    },
    /// Read from a folder already in the project repo.
    Repo {
        /// Path inside the repo.
        path: String,
    },
}

/// Fields needed to add a skill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SkillInputDto {
    /// Skill name.
    pub name: String,
    /// Source of the files.
    pub source: SkillSourceDto,
    /// Role filter.
    pub roles: RoleFilterDto,
}
