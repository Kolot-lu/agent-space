//! Provider ACP `session/set_config_option` mappings from profile data.

use crate::profile::ModeConfigMap;
use kas_domain::PermissionMode;

/// Maps domain permission mode using profile-carried [`ModeConfigMap`] data.
///
/// Returns `None` when the provider has no mode mapping (caller treats that as a no-op).
#[must_use]
pub(super) fn mode_config_value(
    mode_map: Option<ModeConfigMap>,
    mode: PermissionMode,
) -> Option<&'static str> {
    mode_map.map(|map| map.value(mode))
}
