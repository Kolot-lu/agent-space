//! User input for adding or replacing an MCP server. Values travel UI → daemon only.

use crate::SensitiveString;
use crate::dto::RoleFilterDto;
use crate::ids::SecretId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One env or header binding on a user write. Debug redacts the value.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct McpBindingWriteDto {
    /// Env or header name.
    pub name: String,
    /// Plain value. Secret-looking values move into the vault.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub value: Option<SensitiveString>,
    /// Existing vault secret id. Omitted when `value` is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub secret: Option<SecretId>,
}

impl std::fmt::Debug for McpBindingWriteDto {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("McpBindingWriteDto")
            .field("name", &self.name)
            .field("value", &self.value)
            .field("secret", &self.secret)
            .finish()
    }
}

/// MCP transport on a user write.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum McpTransportWriteDto {
    /// Local process.
    Stdio {
        /// Executable.
        command: String,
        /// Arguments.
        args: Vec<String>,
        /// Env bindings.
        env: Vec<McpBindingWriteDto>,
    },
    /// Remote HTTP endpoint.
    Http {
        /// URL.
        url: String,
        /// Header bindings.
        headers: Vec<McpBindingWriteDto>,
    },
}

/// Fields needed to add or replace an MCP server from project settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct McpServerWriteDto {
    /// Server name.
    pub name: String,
    /// Transport.
    pub transport: McpTransportWriteDto,
    /// Role filter.
    pub roles: RoleFilterDto,
}
