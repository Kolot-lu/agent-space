//! Parse plan tool arguments into domain inputs.

use crate::format::bad_args;
use crate::resolve::{
    parse_memory_record_id, parse_phase_id, parse_plan_node_id, parse_task_id, resolve_prefixed_id,
};
use kas_app::TaskPlanInput;
use kas_domain::{
    EdgeKind, Estimate, NodeInput, PhaseId, PhaseInput, PlanNodeId, PlanNodeKind, PlanPath, RepoId,
    TaskSize,
};
use rmcp::ErrorData as McpError;
use serde_json::Value;
use std::str::FromStr;

pub(crate) fn parse_node_kind(raw: &str) -> Result<PlanNodeKind, McpError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "product" => Ok(PlanNodeKind::Product),
        "area" => Ok(PlanNodeKind::Area),
        "module" => Ok(PlanNodeKind::Module),
        "feature" => Ok(PlanNodeKind::Feature),
        other => Err(bad_args(format!(
            "unknown plan node kind `{other}` (expected product|area|module|feature)"
        ))),
    }
}

pub(crate) fn parse_edge_kind(raw: &str) -> Result<EdgeKind, McpError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "depends_on" => Ok(EdgeKind::DependsOn),
        "uses" => Ok(EdgeKind::Uses),
        other => Err(bad_args(format!(
            "unknown edge kind `{other}` (expected depends_on|uses)"
        ))),
    }
}

pub(crate) fn parse_estimate(raw: Option<&Value>) -> Result<Option<Estimate>, McpError> {
    let Some(value) = raw else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    if let Some(size) = value.as_str() {
        return parse_size(size).map(Some);
    }
    if let Some(hours) = value.as_f64() {
        return Estimate::from_hours(hours)
            .map(Some)
            .map_err(|err| bad_args(err.to_string()));
    }
    Err(bad_args("estimate must be s|m|l or a number of hours"))
}

fn parse_size(raw: &str) -> Result<Estimate, McpError> {
    let size = match raw.trim().to_ascii_lowercase().as_str() {
        "s" => TaskSize::S,
        "m" => TaskSize::M,
        "l" => TaskSize::L,
        other => {
            return Err(bad_args(format!(
                "invalid estimate `{other}` (expected s|m|l or hours)"
            )));
        }
    };
    Ok(Estimate::Size(size))
}

pub(crate) fn resolve_node(raw: &str, ids: &[PlanNodeId]) -> Result<PlanNodeId, String> {
    resolve_prefixed_id(raw, parse_plan_node_id, ids, "plan node")
}

pub(crate) fn resolve_phase(raw: &str, ids: &[PhaseId]) -> Result<PhaseId, String> {
    resolve_prefixed_id(raw, parse_phase_id, ids, "phase")
}

pub(crate) fn resolve_task(
    raw: &str,
    ids: &[kas_domain::TaskId],
) -> Result<kas_domain::TaskId, String> {
    resolve_prefixed_id(raw, parse_task_id, ids, "task")
}

pub(crate) fn node_input(
    args: &crate::tools::args::UpsertPlanNodeArgs,
    parent: Option<PlanNodeId>,
    kind: PlanNodeKind,
) -> Result<NodeInput, McpError> {
    let repo = match args
        .repo
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        None => None,
        Some(raw) => {
            Some(RepoId::from_str(raw).map_err(|_| bad_args(format!("invalid repo id: {raw}")))?)
        }
    };
    let mut parsed_paths = Vec::new();
    if let Some(paths) = &args.paths {
        for path in paths {
            parsed_paths.push(PlanPath {
                repo: None,
                path: path.clone(),
            });
        }
    }
    let mut parsed_decisions = Vec::new();
    if let Some(decisions) = &args.decisions {
        for raw in decisions {
            parsed_decisions.push(parse_memory_record_id(raw)?);
        }
    }
    Ok(NodeInput {
        parent,
        kind,
        title: args.title.clone(),
        description: args.description.clone().unwrap_or_default(),
        stack: args.stack.clone().unwrap_or_default(),
        paths: parsed_paths,
        decisions: parsed_decisions,
        repo,
        order: args.order,
    })
}

pub(crate) fn phase_input(
    number: Option<u32>,
    name: String,
    goal: Option<String>,
    exit_criteria: Option<Vec<String>>,
) -> PhaseInput {
    PhaseInput {
        number,
        name,
        goal: goal.unwrap_or_default(),
        exit_criteria: exit_criteria.unwrap_or_default(),
    }
}

pub(crate) fn task_plan_input(
    phase: Option<PhaseId>,
    nodes: Vec<PlanNodeId>,
    estimate: Option<Estimate>,
) -> TaskPlanInput {
    TaskPlanInput {
        phase,
        nodes,
        estimate,
    }
}
