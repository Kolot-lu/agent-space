//! MCP-server and skill settings DTOs. Views never carry secret values.

mod catalog;
mod skill;
mod view;
mod write;

pub use catalog::McpCatalogEntryDto;
pub use skill::SkillViewDto;
pub use view::{McpJsonParseDto, McpParsedServerDto, McpServerSourceDto, McpServerViewDto};
pub use write::{McpBindingWriteDto, McpServerWriteDto, McpTransportWriteDto};
