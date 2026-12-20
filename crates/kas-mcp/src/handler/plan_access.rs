//! Shared plan-tool access: service lookup, id lists and caller scope.

use crate::format::{app_err, text_err};
use crate::handler::McpHandler;
use crate::resolve::{caller_from_ctx, require_coord_caller};
use kas_app::PlanService;
use kas_domain::{PhaseId, PlanNodeId, ProjectId};
use rmcp::model::CallToolResult;
use rmcp::{ErrorData as McpError, RoleServer, service::RequestContext};

pub(super) const PLAN_UNAVAILABLE: &str = "plan is not available";

pub(super) type ToolResult<T> = Result<T, Box<CallToolResult>>;

type ScopedPlan<'a> = Result<(&'a PlanService, ProjectId), CallToolResult>;

pub(super) fn require_plan(handler: &McpHandler) -> ToolResult<&PlanService> {
    handler
        .app
        .plan()
        .ok_or_else(|| Box::new(text_err(PLAN_UNAVAILABLE)))
}

pub(super) async fn project_node_ids(
    plan: &PlanService,
    project: ProjectId,
) -> ToolResult<Vec<PlanNodeId>> {
    ids_from_overview(plan, project, |overview| {
        overview.nodes.iter().map(|view| view.node.id()).collect()
    })
    .await
}

pub(super) async fn project_phase_ids(
    plan: &PlanService,
    project: ProjectId,
) -> ToolResult<Vec<PhaseId>> {
    ids_from_overview(plan, project, |overview| {
        overview.phases.iter().map(|view| view.phase.id()).collect()
    })
    .await
}

async fn ids_from_overview<T>(
    plan: &PlanService,
    project: ProjectId,
    take: impl FnOnce(kas_app::PlanOverview) -> Vec<T>,
) -> ToolResult<Vec<T>> {
    match plan.overview(project, None).await {
        Ok(overview) => Ok(take(overview)),
        Err(err) => Err(Box::new(app_err(&err))),
    }
}

#[allow(clippy::result_large_err)]
pub(super) fn unwrap_tool<T>(result: ToolResult<T>) -> Result<T, CallToolResult> {
    result.map_err(|err| *err)
}

pub(super) fn read_scope<'a>(
    handler: &'a McpHandler,
    ctx: &RequestContext<RoleServer>,
) -> Result<ScopedPlan<'a>, McpError> {
    let caller = caller_from_ctx(ctx, &handler.tokens)?;
    Ok(unwrap_tool(require_plan(handler)).map(|plan| (plan, caller.project_id)))
}

pub(super) fn coord_scope<'a>(
    handler: &'a McpHandler,
    ctx: &RequestContext<RoleServer>,
) -> Result<ScopedPlan<'a>, McpError> {
    let caller = require_coord_caller(ctx, &handler.tokens)?;
    Ok(unwrap_tool(require_plan(handler)).map(|plan| (plan, caller.project_id)))
}

#[allow(clippy::result_large_err)]
pub(super) fn parsed_id<T>(value: Result<T, String>) -> Result<T, CallToolResult> {
    value.map_err(text_err)
}

pub(super) async fn nodes_for(
    plan: &PlanService,
    project: ProjectId,
) -> ToolResult<Vec<PlanNodeId>> {
    project_node_ids(plan, project).await
}

pub(super) async fn phases_for(plan: &PlanService, project: ProjectId) -> ToolResult<Vec<PhaseId>> {
    project_phase_ids(plan, project).await
}

macro_rules! take_plan {
    ($value:expr) => {
        match $value {
            Ok(inner) => inner,
            Err(err) => return Ok(err),
        }
    };
}

pub(super) use take_plan;
