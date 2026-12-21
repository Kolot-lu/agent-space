//! Per-project MCP servers and skills: names, transports, sources and configs.

mod env;
mod names;
mod roles;
mod server;
mod skill;

pub use env::{EnvBinding, EnvValue};
pub use names::{McpServerName, SkillName};
pub use roles::RoleFilter;
pub use server::{McpServerConfig, McpServerInput, McpTransport, ToolSource};
pub use skill::{Skill, SkillInput, SkillSource};

#[cfg(test)]
mod tests;
