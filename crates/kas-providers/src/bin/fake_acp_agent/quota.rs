//! Fake-agent quota capability, `quota/status` and `quota/status_update`.

use super::script::Script;
use super::turn::AgentState;
use agent_client_protocol::v1::schema::{
    QuotaCapabilities, QuotaPool, QuotaStatusRequest, QuotaStatusResponse,
    QuotaStatusUpdateNotification,
};
use agent_client_protocol::{Client, Result};
use serde_json::Value;

pub(crate) fn quota_capabilities(script: &Script) -> Option<QuotaCapabilities> {
    script.quota.as_ref().map(|_| QuotaCapabilities::new())
}

pub(crate) fn quota_pools(script: &Script) -> Result<Vec<QuotaPool>> {
    let Some(quota) = &script.quota else {
        return Ok(Vec::new());
    };
    pools_from_value(quota)
}

pub(crate) fn handle_quota_status(
    state: &AgentState,
    _request: QuotaStatusRequest,
    responder: agent_client_protocol::v1::Responder<QuotaStatusResponse>,
) -> Result<()> {
    append_quota_log();
    let pools = quota_pools(&state.script)?;
    responder.respond(QuotaStatusResponse::new(pools))
}

pub(crate) fn status_update(script: &Script) -> Result<Option<QuotaStatusUpdateNotification>> {
    if script.quota.is_none() {
        return Ok(None);
    }
    Ok(Some(QuotaStatusUpdateNotification::new(quota_pools(
        script,
    )?)))
}

fn pools_from_value(quota: &Value) -> Result<Vec<QuotaPool>> {
    let pools = quota
        .get("pools")
        .cloned()
        .unwrap_or_else(|| Value::Array(Vec::new()));
    serde_json::from_value(pools).map_err(|err| {
        agent_client_protocol::Error::new(
            agent_client_protocol::ErrorCode::INTERNAL_ERROR,
            format!("invalid quota script pools: {err}"),
        )
    })
}

fn append_quota_log() {
    super::append_env_bytes("FAKE_ACP_QUOTA_LOG", b"quota/status\n");
}

/// Sends one `quota/status_update` after `session/new` when the script has quota.
pub(crate) fn send_update_after_session_new(
    script: &Script,
    cx: &agent_client_protocol::v1::ConnectionTo<Client>,
) -> Result<()> {
    if let Some(update) = status_update(script)? {
        cx.send_notification(update)?;
    }
    Ok(())
}
