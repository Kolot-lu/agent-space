//! MCP tool surface exposed to agents and external AI apps.
//!
//! Exposes coordinator and worker toolsets over streamable HTTP. Tools call into
//! `as-app` services and return short text. HTTP mounting belongs in `as-server`
//! via [`McpSurface`].

mod app;
mod auth;
mod format;
mod handler;
mod resolve;
mod surface;
mod tools;

pub use app::McpApp;
pub use auth::{McpCaller, TokenRegistry, TokenRegistryError, ToolsetKind};
pub use surface::McpSurface;
