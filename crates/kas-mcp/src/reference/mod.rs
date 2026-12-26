//! Public MCP tool reference rendered from the live tool routers.
//!
//! The markdown in `docs/mcp-tools.md` is produced by [`tool_reference_markdown`]; an integration
//! test keeps the checked-in file in sync with the code.

mod areas;
mod render;
mod schema;

pub use render::tool_reference_markdown;
