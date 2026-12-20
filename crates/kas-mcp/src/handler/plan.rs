//! Plan read tools for coordinator and worker.

use super::plan_access::{nodes_for, parsed_id, phases_for, read_scope, take_plan, unwrap_tool};
use super::plan_parse::{resolve_node, resolve_phase};
use crate::format::{
    format_phase, format_plan_node, format_plan_overview, format_progress, map_app_result, text_ok,
};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::tools::args::{GetPhaseArgs, GetPlanNodeArgs, GetPlanOverviewArgs};

#[tool_router(router = plan_read_router, vis = "pub(crate)")]
impl McpHandler {
    /// Plan tree, phases and product forecast.
    #[tool(description = "Plan overview: indented tree, phases and product forecast (depth?)")]
    async fn get_plan_overview(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<GetPlanOverviewArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (plan, project) = take_plan!(read_scope(self, &ctx)?);
        Ok(map_app_result(
            plan.overview(project, args.depth).await,
            |overview| text_ok(format_plan_overview(&overview)),
        ))
    }

    /// One plan node with tasks, paths and decisions.
    #[tool(description = "Get a plan node by id (short prefix accepted when unique)")]
    async fn get_plan_node(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<GetPlanNodeArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (plan, project) = take_plan!(read_scope(self, &ctx)?);
        let ids = take_plan!(unwrap_tool(nodes_for(plan, project).await));
        let id = take_plan!(parsed_id(resolve_node(&args.id, &ids)));
        Ok(map_app_result(plan.node(project, id).await, |detail| {
            text_ok(format_plan_node(&detail))
        }))
    }

    /// Phase goal, exit criteria, tasks and forecast.
    #[tool(description = "Get a phase by id (short prefix accepted when unique)")]
    async fn get_phase(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<GetPhaseArgs>,
    ) -> Result<CallToolResult, McpError> {
        let scoped = take_plan!(read_scope(self, &ctx)?);
        let ids = take_plan!(unwrap_tool(phases_for(scoped.0, scoped.1).await));
        let id = take_plan!(parsed_id(resolve_phase(&args.id, &ids)));
        Ok(map_app_result(
            scoped.0.phase(scoped.1, id).await,
            |detail| text_ok(format_phase(&detail)),
        ))
    }

    /// Product and per-phase progress with forecasts.
    #[tool(description = "Product and per-phase progress with P50/P85 forecast")]
    async fn get_progress(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let (plan, project) = take_plan!(read_scope(self, &ctx)?);
        let report = plan.progress(project).await;
        Ok(map_app_result(report, |value| {
            text_ok(format_progress(&value))
        }))
    }
}
