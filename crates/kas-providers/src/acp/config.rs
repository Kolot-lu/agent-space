//! Provider-specific ACP `session/set_config_option` mappings.

use crate::profiles::{claude_mode_config_value, cursor_mode_config_value};
use kas_domain::PermissionMode;

/// Maps domain permission mode onto the provider's ACP `session/set_config_option` `mode` value.
///
/// Returns `None` for providers without a mapping (caller treats that as a no-op).
pub(super) fn mode_config_value(provider: &str, mode: PermissionMode) -> Option<&'static str> {
    match provider {
        "claude" => Some(claude_mode_config_value(mode)),
        "cursor" => Some(cursor_mode_config_value(mode)),
        _ => None,
    }
}
