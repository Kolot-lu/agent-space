//! Per-provider launch profiles and ACP config helpers.
//!
//! Adding a provider means one module here plus fixtures; callers must not `match` on
//! provider names outside this crate.

mod claude;

pub use claude::{CLAUDE_SUPPORTS_MCP, LIVE_PROVIDER_CHECK_ENV, resolve_claude_acp_binary};

pub(crate) use claude::{check_claude, claude_mode_config_value, claude_model_config_value};
