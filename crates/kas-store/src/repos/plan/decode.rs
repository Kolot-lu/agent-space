//! Decode stored plan rows into domain values.

use super::{NodePayload, PhasePayload};
use crate::codec::{from_json, nanos_to_time, parse_enum, parse_id, u32_col};
use kas_app::{AppError, AppResult};
use kas_domain::{Phase, PlanEdge, PlanNode, PlanNodeId};

pub(super) fn decode_node(
    row: (
        String,
        String,
        Option<String>,
        i64,
        String,
        String,
        i64,
        i64,
    ),
) -> AppResult<PlanNode> {
    let (id, project_id, parent_id, ord, kind, payload, created_at, updated_at) = row;
    let payload: NodePayload = from_json(&payload)?;
    let parent = parent_id
        .as_deref()
        .map(|value| parse_id::<PlanNodeId>(value, "plan node parent"))
        .transpose()?;
    PlanNode::restore(
        parse_id(&id, "plan node")?,
        parse_id(&project_id, "plan node project")?,
        parse_enum(&kind, "plan node kind")?,
        parent,
        u32_col(ord, "plan node order")?,
        payload.title,
        payload.description,
        payload.stack,
        payload.paths,
        payload.decisions,
        payload.repo,
        payload.source,
        payload.reconciliation,
        payload.reconciliation_accepted,
        nanos_to_time(created_at)?,
        nanos_to_time(updated_at)?,
    )
    .map_err(|err| AppError::Storage(format!("plan node `{id}`: {err}")))
}

pub(super) fn decode_phase(
    id: &str,
    project_id: &str,
    number: i64,
    payload: &str,
) -> AppResult<Phase> {
    let payload: PhasePayload = from_json(payload)?;
    Phase::restore(
        parse_id(id, "phase")?,
        parse_id(project_id, "phase project")?,
        u32_col(number, "phase number")?,
        payload.name,
        payload.goal,
        payload.exit_criteria,
        payload.created_at,
    )
    .map_err(|err| AppError::Storage(format!("phase `{id}`: {err}")))
}

pub(super) fn decode_edge(from: &str, to: &str, kind: &str) -> AppResult<PlanEdge> {
    Ok(PlanEdge {
        from: parse_id(from, "plan edge from")?,
        to: parse_id(to, "plan edge to")?,
        kind: parse_enum(kind, "plan edge kind")?,
    })
}
