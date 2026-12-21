//! Built-in MCP catalog entries. Required env names only; never values.

use crate::dto::{McpTransportDto, RoleFilterDto};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One catalog template the settings screen can instantiate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct McpCatalogEntryDto {
    /// Stable catalog id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Short description.
    pub description: String,
    /// Transport template without values.
    pub transport: McpTransportDto,
    /// Env or header names the user must fill.
    pub required_env: Vec<String>,
    /// Suggested role filter.
    pub roles_hint: RoleFilterDto,
}
