//! Provider ACP `session/set_config_option` mappings from profile data.

use crate::profile::{ModeConfigMap, ModelConfigStyle, ProviderProfile};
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

/// Profile data for the `session/set_config_option` calls made at session start.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct SessionConfig {
    /// Permission mode → ACP `mode` values.
    pub(super) mode_map: Option<ModeConfigMap>,
    /// Domain model id → ACP `model` value.
    pub(super) model_style: Option<ModelConfigStyle>,
    /// ACP config id for the reasoning effort.
    pub(super) effort_config: Option<&'static str>,
}

impl SessionConfig {
    pub(super) fn from_profile(profile: &ProviderProfile) -> Self {
        Self {
            mode_map: profile.mode_config(),
            model_style: profile.model_config(),
            effort_config: profile.effort_config(),
        }
    }
}

/// The `session/set_config_option` calls (config id, value) that switch a live session to
/// `model`: the model, then its reasoning effort when the provider has an effort option.
///
/// Empty when the provider has no model option.
pub(super) fn live_model_changes(
    config: SessionConfig,
    model: &ModelChoice,
) -> Vec<(&'static str, String)> {
    let Some(style) = config.model_style else {
        return Vec::new();
    };
    let mut changes = vec![("model", style.value(&model.model))];
    if let (Some(config_id), Some(effort)) = (config.effort_config, &model.reasoning_effort) {
        changes.push((config_id, effort.as_str().to_owned()));
    }
    changes
}

/// Sets the model, permission mode and reasoning effort on a freshly created or reloaded
/// session.
///
/// A rejected effort is logged and the session goes on with the provider's default effort:
/// the model and mode are what the session cannot do without.
pub(super) async fn apply_provider_session_config(
    cx: &agent_client_protocol::v1::ConnectionTo<Agent>,
    config: SessionConfig,
    session_id: &agent_client_protocol::v1::schema::SessionId,
    model: &ModelChoice,
    permission_mode: PermissionMode,
) -> Result<(), agent_client_protocol::Error> {
    let Some(style) = config.model_style else {
        return Ok(());
    };
    let Some(permission_config) = mode_config_value(config.mode_map, permission_mode) else {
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
    if let (Some(config_id), Some(effort)) = (config.effort_config, &model.reasoning_effort) {
        let sent = cx
            .send_request(SetSessionConfigOptionRequest::new(
                session_id.clone(),
                config_id,
                effort.as_str(),
            ))
            .block_task()
            .await;
        if let Err(err) = sent {
            tracing::warn!(%err, effort = effort.as_str(), "ACP reasoning effort was not applied");
        }
    }
    Ok(())
}
