//! Project MCP servers: catalog, parse, merge, launch resolution and user mutations.

mod catalog;
mod launch;
mod mutate;
mod parse;
mod repo;
mod request;
mod resolve;
mod service;
mod skills;
mod skills_launch;
mod skills_mutate;
mod vault;
mod view;

pub use catalog::{CatalogEntry, list_catalog};
pub use launch::LaunchServers;
pub use parse::{ParsedServer, parse_mcp_json};
pub use request::McpRequest;
pub use service::ToolingService;
pub use skills::project_skills_root;
pub use view::{EnvBindingView, LaunchSkillRef, McpServerView, SkillView, TransportView};
