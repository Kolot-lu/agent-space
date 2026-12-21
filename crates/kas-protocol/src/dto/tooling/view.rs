//! Listed MCP servers and a parse preview. Values are never included.

use crate::dto::{McpTransportDto, RoleFilterDto};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Where a listed MCP server came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum McpServerSourceDto {
    /// Added in project settings.
    User,
    /// Instantiated from the built-in catalog.
    Catalog {
        /// Catalog entry id.
        entry: String,
    },
    /// Read from a repository MCP file. Read-only.
    Repo {
        /// Path of the repo file.
        path: String,
    },
}

/// One listed MCP server. Bindings carry names and secret names only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct McpServerViewDto {
    /// Server name. Unique per project; the service keys mutations by this name.
    pub id: String,
    /// Same as [`Self::id`].
    pub name: String,
    /// Transport kind and non-secret fields.
    pub transport: McpTransportDto,
    /// Role filter.
    pub roles: RoleFilterDto,
    /// Whether launch offers the server.
    pub enabled: bool,
    /// Stored source, or the repo path.
    pub source: McpServerSourceDto,
    /// True when a stored secret binding can no longer be resolved.
    pub missing_secret: bool,
    /// Vault secret name that is missing. Never a value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing_secret_name: Option<String>,
}

/// One server from pasted MCP JSON. Bindings carry names only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct McpParsedServerDto {
    /// Server name.
    pub name: String,
    /// Transport without values.
    pub transport: McpTransportDto,
    /// Env or header names whose values look secret.
    pub secret_keys: Vec<String>,
}

/// Preview of pasted MCP JSON. Values are never included.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct McpJsonParseDto {
    /// Parsed servers in file order.
    pub servers: Vec<McpParsedServerDto>,
    /// Env or header names that would move into the vault.
    pub vault_keys: Vec<String>,
}
