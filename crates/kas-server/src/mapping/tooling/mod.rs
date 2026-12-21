//! MCP-server and skill settings mapping. Secret values never leave the daemon.

mod catalog;
mod skill;
mod view;
mod write;

pub(crate) use catalog::catalog_entry;
pub(crate) use skill::{skill_input_in, skill_name_in, skill_view};
pub(crate) use view::{missing_secret_name, parse_preview, server_name_in, server_view};
pub(crate) use write::{roles_in, roles_only, write_in};
