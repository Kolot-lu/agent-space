//! App limit timer types → protocol DTOs.

use super::ids::agent_id_out;
use super::time::unix_millis;
use kas_app::LimitState as AppLimitState;
use kas_protocol::LimitState;

/// Maps an app limit timer into the wire DTO.
#[must_use]
pub(crate) fn limit_state(state: &AppLimitState, provider_name: &str) -> LimitState {
    LimitState {
        provider: state.provider.to_string(),
        provider_name: provider_name.to_owned(),
        kind: state.kind.name().to_owned(),
        resets_at: state.resets_at.map(unix_millis),
        next_check_at: unix_millis(state.next_check_at),
        agents: state.agents.iter().copied().map(agent_id_out).collect(),
    }
}
