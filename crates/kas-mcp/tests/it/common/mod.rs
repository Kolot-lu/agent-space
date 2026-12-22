//! Shared HTTP fixture helpers for kas-mcp integration tests.

#![allow(clippy::expect_used, clippy::unwrap_used, dead_code)]

pub(crate) mod commands;
pub(crate) mod fixture;
pub(crate) mod hide;
pub(crate) mod http;
pub(crate) mod mcp_storage;
pub(crate) mod merge_queue;
pub(crate) mod permissions;
pub(crate) mod questions;
pub(crate) mod seed;
pub(crate) mod templates;

pub(crate) const INIT_BODY: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#;
pub(crate) const LIST_BODY: &str = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#;
