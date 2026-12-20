//! Wire plan inputs, ids and estimates → application types.

use kas_app::{AppError, TaskPlanInput};
use kas_domain::{
    self as domain, EdgeKind as DomainEdge, Estimate as DomainEst, NodeInput, PhaseInput,
    PlanNodeKind as DomainKind, PlanPath as DomainPath, TaskSize as DomainSize,
};
use kas_protocol::{
    self as wire, ApiError, EdgeKind, Estimate, PlanEdge, PlanNodeId, PlanNodeInput, PlanNodeKind,
    PlanPath, PlanPhaseInput, TaskSize,
};

/// Wire plan-node id → domain.
pub(crate) fn parse_plan_node_id(id: &PlanNodeId) -> Result<domain::PlanNodeId, ApiError> {
    parse_uuid(id.as_str(), "plan node")
}

/// Wire phase id → domain.
pub(crate) fn parse_phase_id(id: &wire::PhaseId) -> Result<domain::PhaseId, ApiError> {
    parse_uuid(id.as_str(), "phase")
}

/// Wire node input → domain.
pub(crate) fn node_input_in(input: PlanNodeInput) -> Result<NodeInput, ApiError> {
    Ok(NodeInput {
        parent: input.parent.as_ref().map(parse_plan_node_id).transpose()?,
        kind: node_kind_in(input.kind),
        title: input.title,
        description: input.description,
        stack: input.stack,
        paths: input
            .paths
            .into_iter()
            .map(plan_path_in)
            .collect::<Result<_, _>>()?,
        decisions: input
            .decisions
            .iter()
            .map(crate::mapping::parse_memory_record_id)
            .collect::<Result<_, _>>()?,
        repo: input
            .repo
            .as_ref()
            .map(crate::mapping::parse_repo_id)
            .transpose()?,
        order: input.order,
    })
}

/// Wire phase input → domain.
#[must_use]
pub(crate) fn phase_input_in(input: PlanPhaseInput) -> PhaseInput {
    PhaseInput {
        number: input.number,
        name: input.name,
        goal: input.goal,
        exit_criteria: input.exit_criteria,
    }
}

/// Wire edge → domain.
pub(crate) fn plan_edge_in(edge: &PlanEdge) -> Result<domain::PlanEdge, ApiError> {
    Ok(domain::PlanEdge {
        from: parse_plan_node_id(&edge.from)?,
        to: parse_plan_node_id(&edge.to)?,
        kind: edge_kind_in(edge.kind),
    })
}

/// Wire task-plan fields → application input.
pub(crate) fn task_plan_in(
    phase: Option<&wire::PhaseId>,
    nodes: &[PlanNodeId],
    estimate: Option<Estimate>,
) -> Result<TaskPlanInput, ApiError> {
    Ok(TaskPlanInput {
        phase: phase.map(parse_phase_id).transpose()?,
        nodes: nodes
            .iter()
            .map(parse_plan_node_id)
            .collect::<Result<_, _>>()?,
        estimate: estimate.map(estimate_in).transpose()?,
    })
}

fn plan_path_in(path: PlanPath) -> Result<DomainPath, ApiError> {
    Ok(DomainPath {
        repo: path
            .repo
            .as_ref()
            .map(crate::mapping::parse_repo_id)
            .transpose()?,
        path: path.path,
    })
}

fn estimate_in(estimate: Estimate) -> Result<DomainEst, ApiError> {
    match estimate {
        Estimate::Size(size) => Ok(DomainEst::Size(task_size_in(size))),
        Estimate::Hours(hours) => DomainEst::from_hours(hours).map_err(domain_err),
    }
}

fn domain_err(err: domain::DomainError) -> ApiError {
    crate::mapping::api_error(AppError::Domain(err))
}

fn parse_uuid<T: std::str::FromStr>(raw: &str, label: &str) -> Result<T, ApiError> {
    raw.parse().map_err(|_| ApiError {
        code: wire::ErrorCode::BadRequest,
        message: format!("invalid {label} id `{raw}`"),
    })
}

fn node_kind_in(kind: PlanNodeKind) -> DomainKind {
    match kind {
        PlanNodeKind::Product => DomainKind::Product,
        PlanNodeKind::Area => DomainKind::Area,
        PlanNodeKind::Module => DomainKind::Module,
        PlanNodeKind::Feature => DomainKind::Feature,
    }
}

fn edge_kind_in(kind: EdgeKind) -> DomainEdge {
    match kind {
        EdgeKind::DependsOn => DomainEdge::DependsOn,
        EdgeKind::Uses => DomainEdge::Uses,
    }
}

fn task_size_in(size: TaskSize) -> DomainSize {
    match size {
        TaskSize::S => DomainSize::S,
        TaskSize::M => DomainSize::M,
        TaskSize::L => DomainSize::L,
    }
}
