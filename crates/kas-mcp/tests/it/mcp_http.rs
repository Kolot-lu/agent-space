//! HTTP tests for kas-mcp auth and toolsets.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "mcp_http/attachments.rs"]
mod attachments;
#[path = "mcp_http/auth.rs"]
mod auth;
#[path = "mcp_http/memory.rs"]
mod memory;
#[path = "mcp_http/memory_repos.rs"]
mod memory_repos;
#[path = "mcp_http/memory_support.rs"]
mod memory_support;
#[path = "mcp_http/plan.rs"]
mod plan;
#[path = "mcp_http/project.rs"]
mod project;
#[path = "mcp_http/rules.rs"]
mod rules;
#[path = "mcp_http/schemas.rs"]
mod schemas;
#[path = "mcp_http/support.rs"]
mod support;
