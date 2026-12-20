//! Short-id printing and unique-prefix resolution for plan (and reused) ids.

use crate::format::bad_args;
use kas_domain::{PhaseId, PlanNodeId};
use rmcp::ErrorData as McpError;
use std::str::FromStr;

/// First eight characters of an id, as printed in plan tool results.
#[must_use]
pub(crate) fn short_id(id: impl std::fmt::Display) -> String {
    id.to_string().chars().take(8).collect()
}

/// Parse a plan node id UUID string.
pub(crate) fn parse_plan_node_id(raw: &str) -> Result<PlanNodeId, McpError> {
    PlanNodeId::from_str(raw.trim()).map_err(|_| bad_args(format!("invalid plan node id: {raw}")))
}

/// Parse a phase id UUID string.
pub(crate) fn parse_phase_id(raw: &str) -> Result<PhaseId, McpError> {
    PhaseId::from_str(raw.trim()).map_err(|_| bad_args(format!("invalid phase id: {raw}")))
}

/// Full uuid, or a unique prefix of at least eight characters among `ids`.
pub(crate) fn resolve_prefixed_id<T>(
    raw: &str,
    parse: impl Fn(&str) -> Result<T, McpError>,
    ids: &[T],
    kind: &str,
) -> Result<T, String>
where
    T: Copy + Eq + std::fmt::Display,
{
    let trimmed = raw.trim();
    if let Ok(id) = parse(trimmed) {
        return Ok(id);
    }
    if trimmed.len() < 8 {
        return Err(format!("invalid {kind} id: {raw}"));
    }
    let needle = trimmed.to_ascii_lowercase();
    let matches: Vec<T> = ids
        .iter()
        .copied()
        .filter(|id| id.to_string().to_ascii_lowercase().starts_with(&needle))
        .collect();
    match matches.as_slice() {
        [id] => Ok(*id),
        [] => Err(format!("{kind} `{raw}` not found")),
        _ => Err(format!("{kind} id `{raw}` is not unique")),
    }
}
