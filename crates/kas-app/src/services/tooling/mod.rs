//! Project MCP servers: catalog, parse, merge, launch resolution and user mutations.

mod catalog;
mod launch;
mod mutate;
mod parse;
mod repo;
mod resolve;
mod service;
mod vault;
mod view;

pub use catalog::{CatalogEntry, list_catalog};
pub use launch::{LaunchMcpServer, LaunchServers, LaunchTransport};
pub use parse::{ParsedServer, parse_mcp_json};
pub use service::ToolingService;
pub use view::{EnvBindingView, McpServerView, TransportView};
