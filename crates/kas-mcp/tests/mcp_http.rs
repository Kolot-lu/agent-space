//! HTTP tests for kas-mcp auth and toolsets.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

#[path = "mcp_http/attachments.rs"]
mod attachments;
#[path = "mcp_http/auth.rs"]
mod auth;
#[path = "mcp_http/project.rs"]
mod project;
#[path = "mcp_http/schemas.rs"]
mod schemas;
#[path = "mcp_http/support.rs"]
mod support;
