//! MCP-server settings DTOs. Views never carry secret values.

mod catalog;
mod view;
mod write;

pub use catalog::McpCatalogEntryDto;
pub use view::{McpJsonParseDto, McpParsedServerDto, McpServerSourceDto, McpServerViewDto};
pub use write::{McpBindingWriteDto, McpServerWriteDto, McpTransportWriteDto};
