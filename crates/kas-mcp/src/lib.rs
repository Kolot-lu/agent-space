//! MCP tool surface exposed to agents and external AI apps.
//!
//! Exposes coordinator and worker toolsets over streamable HTTP. Tools call into
//! `kas-app` services and return short text. HTTP mounting belongs in `kas-server`
//! via [`McpSurface`].

mod access;
mod app;
mod auth;
mod exec_secrets;
mod format;
mod handler;
pub mod reference;
mod resolve;
mod resolve_ids;
mod resolve_parse;
mod surface;
mod tools;

pub use access::TokenMcpAccess;
pub use app::McpApp;
pub use auth::{McpCaller, TokenRegistry, TokenRegistryError, ToolsetKind};
pub use surface::McpSurface;
