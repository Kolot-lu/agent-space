//! Apply phase, nodes and estimate to a task.

use super::plan_access::{
    parsed_id, project_node_ids, project_phase_ids, require_plan, take_plan, unwrap_tool,
};
use super::plan_parse::{
    parse_estimate, resolve_node, resolve_phase, resolve_task, task_plan_input,
};
use crate::format::{app_err, format_task_plan, map_app_result, text_err, text_ok};
use crate::handler::McpHandler;
use kas_domain::{PlanNodeId, ProjectId};

pub(super) async fn apply_task_plan(
    handler: &McpHandler,
    project: ProjectId,
    task: &str,
    phase: Option<&str>,
    nodes: Option<&[String]>,
    estimate: Option<&serde_json::Value>,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    let plan = take_plan!(unwrap_tool(require_plan(handler)));
    let tasks = match handler.app.tasks().list(project).await {
        Ok(tasks) => tasks,
        Err(err) => return Ok(app_err(&err)),
    };
    let task_ids: Vec<_> = tasks.iter().map(kas_domain::Task::id).collect();
    let task_id = take_plan!(parsed_id(resolve_task(task, &task_ids)));
    let phase_ids = take_plan!(unwrap_tool(project_phase_ids(plan, project).await));
    let node_ids = take_plan!(unwrap_tool(project_node_ids(plan, project).await));
    let phase = take_plan!(optional_phase(phase, &phase_ids));
    let resolved_nodes = match resolve_many(nodes, &node_ids) {
        Ok(ids) => ids,
        Err(message) => return Ok(text_err(message)),
    };
    let estimate = parse_estimate(estimate)?;
    Ok(map_app_result(
        plan.set_task_plan(
            project,
            task_id,
            task_plan_input(phase, resolved_nodes, estimate),
        )
        .await,
        |saved| text_ok(format_task_plan(&saved)),
    ))
}

#[allow(clippy::result_large_err)]
fn optional_phase(
    raw: Option<&str>,
    ids: &[kas_domain::PhaseId],
) -> Result<Option<kas_domain::PhaseId>, rmcp::model::CallToolResult> {
    match raw.map(str::trim).filter(|value| !value.is_empty()) {
        None => Ok(None),
        Some(value) => parsed_id(resolve_phase(value, ids)).map(Some),
    }
}

fn resolve_many(raw: Option<&[String]>, ids: &[PlanNodeId]) -> Result<Vec<PlanNodeId>, String> {
    raw.unwrap_or(&[])
        .iter()
        .map(|value| resolve_node(value, ids))
        .collect()
}
