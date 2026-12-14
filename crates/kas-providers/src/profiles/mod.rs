//! Per-provider launch profiles and ACP config helpers.
//!
//! Adding a provider means one module here plus fixtures; callers must not `match` on
//! provider names outside this crate.

mod claude;
mod cursor;
mod health;
mod path_util;

pub use claude::resolve_claude_acp_binary;
pub use cursor::resolve_cursor_agent_binary;
pub use health::LIVE_PROVIDER_CHECK_ENV;
pub(crate) use path_util::{probe_version, resolve_env_override};

pub(crate) use claude::{
    check_claude, claude_mode_config_value, claude_model_config_value, parse_claude_auth,
};
pub(crate) use cursor::{
    check_cursor, cursor_mode_config_value, cursor_model_config_value, parse_cursor_auth,
};
