//! MCP-server settings mapping. Secret values never leave the daemon.

mod catalog;
mod view;
mod write;

pub(crate) use catalog::catalog_entry;
pub(crate) use view::{missing_secret_name, parse_preview, server_name_in, server_view};
pub(crate) use write::{roles_in, roles_only, write_in};
