//! Per-provider launch profiles and ACP config helpers.
//!
//! Adding a provider: `profiles/<name>/{mod,setup}.rs` (`*_SETUP` + profile builders) and
//! one arm in [`specs::setup_spec_for`]. Callers must not `match` on provider names in
//! `setup/**` or `registry/**` — auth/health are function pointers on the setup spec.

mod acp_cli;
mod claude;
mod cursor;
mod health;
mod opencode;
mod path_util;
mod specs;

pub(crate) use claude::AdapterLookup;
pub use claude::{
    ADAPTER_ONLY_DIR, adapter_file_name, managed_adapter, resolve_claude_acp_binary,
};
pub use cursor::resolve_cursor_agent_binary;
pub use health::LIVE_PROVIDER_CHECK_ENV;
pub(crate) use health::{installed_health, missing_binary_health};
pub use opencode::resolve_opencode_binary;
pub(crate) use path_util::{probe_version, resolve_env_override};
pub(crate) use specs::setup_spec_for;
