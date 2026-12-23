//! Provider ACP `session/set_config_option` mappings from profile data.

use crate::profile::{ModeConfigMap, ModelConfigStyle};
use agent_client_protocol::Agent;
use agent_client_protocol::v1::schema::SetSessionConfigOptionRequest;
use kas_domain::{ModelChoice, PermissionMode};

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

/// Sets the model and permission mode on a freshly created or reloaded session.
pub(super) async fn apply_provider_session_config(
    cx: &agent_client_protocol::v1::ConnectionTo<Agent>,
    mode_map: Option<ModeConfigMap>,
    model_style: Option<ModelConfigStyle>,
    session_id: &agent_client_protocol::v1::schema::SessionId,
    model: &ModelChoice,
    permission_mode: PermissionMode,
) -> Result<(), agent_client_protocol::Error> {
    let Some(style) = model_style else {
        return Ok(());
    };
    let Some(permission_config) = mode_config_value(mode_map, permission_mode) else {
        return Ok(());
    };
    let model_config = style.value(&model.model);
    cx.send_request(SetSessionConfigOptionRequest::new(
        session_id.clone(),
        "model",
        model_config.as_str(),
    ))
    .block_task()
    .await?;
    cx.send_request(SetSessionConfigOptionRequest::new(
        session_id.clone(),
        "mode",
        permission_config,
    ))
    .block_task()
    .await?;
    Ok(())
}
