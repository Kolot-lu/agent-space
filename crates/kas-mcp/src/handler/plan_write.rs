//! Coordinator plan write tools.

use super::plan_access::{coord_scope, nodes_for, parsed_id, phases_for, take_plan, unwrap_tool};
use super::plan_parse::{
    node_input, parse_edge_kind, parse_node_kind, phase_input, resolve_node, resolve_phase,
};
use super::plan_task::apply_task_plan;
use crate::format::{map_app_result, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::short_id;
use crate::tools::args::{
    DeletePhaseArgs, DeletePlanNodeArgs, LinkNodesArgs, SetTaskPlanArgs, UpsertPhaseArgs,
    UpsertPlanNodeArgs,
};
use kas_app::PlanService;
use kas_domain::{PhaseId, PlanEdge, PlanNodeId, ProjectId};

#[tool_router(router = plan_write_router, vis = "pub(crate)")]
impl McpHandler {
    /// Creates or updates a plan node.
    #[tool(
        description = "Create or update a plan node (id?, parent?, kind, title, description?, stack?, paths?, decisions?, repo?, order?)"
    )]
    async fn upsert_plan_node(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<UpsertPlanNodeArgs>,
    ) -> Result<CallToolResult, McpError> {
        upsert_node_tool(self, &ctx, args).await
    }

    /// Deletes a plan node.
    #[tool(description = "Delete a plan node (cascade? deletes the subtree)")]
    async fn delete_plan_node(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<DeletePlanNodeArgs>,
    ) -> Result<CallToolResult, McpError> {
        delete_node_tool(self, &ctx, args).await
    }

    /// Stores a plan edge.
    #[tool(description = "Link two plan nodes (from, to, kind=depends_on|uses)")]
    async fn link_nodes(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<LinkNodesArgs>,
    ) -> Result<CallToolResult, McpError> {
        mutate_edge(self, &ctx, args, true).await
    }

    /// Removes a plan edge.
    #[tool(description = "Unlink two plan nodes (from, to, kind=depends_on|uses)")]
    async fn unlink_nodes(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<LinkNodesArgs>,
    ) -> Result<CallToolResult, McpError> {
        let removing = false;
        mutate_edge(self, &ctx, args, removing).await
    }

    /// Creates or updates a phase.
    #[tool(description = "Create or update a phase (id?, number?, name, goal?, exit_criteria?)")]
    async fn upsert_phase(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<UpsertPhaseArgs>,
    ) -> Result<CallToolResult, McpError> {
        upsert_phase_tool(self, &ctx, args).await
    }

    /// Deletes a phase, optionally moving its tasks.
    #[tool(description = "Delete a phase (reassign_to? moves its tasks)")]
    async fn delete_phase(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<DeletePhaseArgs>,
    ) -> Result<CallToolResult, McpError> {
        delete_phase_tool(self, &ctx, args).await
    }

    /// Replaces a task's phase, nodes and estimate.
    #[tool(description = "Set a task's phase, nodes and estimate (omitted fields are cleared)")]
    async fn set_task_plan(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<SetTaskPlanArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (_plan, project) = take_plan!(coord_scope(self, &ctx)?);
        apply_task_plan(
            self,
            project,
            &args.task,
            args.phase.as_deref(),
            args.nodes.as_deref(),
            args.estimate.as_ref(),
        )
        .await
    }
}

async fn upsert_node_tool(
    handler: &McpHandler,
    ctx: &RequestContext<RoleServer>,
    args: UpsertPlanNodeArgs,
) -> Result<CallToolResult, McpError> {
    let scoped = take_plan!(coord_nodes(handler, ctx).await?);
    let id = take_plan!(optional_id(args.id.as_deref(), &scoped.2, resolve_node));
    let parent = take_plan!(optional_id(args.parent.as_deref(), &scoped.2, resolve_node));
    let kind = parse_node_kind(&args.kind)?;
    let input = node_input(&args, parent, kind)?;
    Ok(map_app_result(
        scoped.0.upsert_node(scoped.1, id, input).await,
        |node| text_ok(format!("id={}", short_id(node.id()))),
    ))
}

async fn delete_node_tool(
    handler: &McpHandler,
    ctx: &RequestContext<RoleServer>,
    args: DeletePlanNodeArgs,
) -> Result<CallToolResult, McpError> {
    let (plan, project, ids) = take_plan!(coord_nodes(handler, ctx).await?);
    let id = take_plan!(parsed_id(resolve_node(&args.id, &ids)));
    let cascade = args.cascade.unwrap_or(false);
    Ok(map_app_result(
        plan.delete_node(project, id, cascade).await,
        |count| text_ok(format!("deleted {count} node(s)")),
    ))
}

async fn upsert_phase_tool(
    handler: &McpHandler,
    ctx: &RequestContext<RoleServer>,
    args: UpsertPhaseArgs,
) -> Result<CallToolResult, McpError> {
    let (plan, project, ids) = take_plan!(coord_phases(handler, ctx).await?);
    let id = take_plan!(optional_id(args.id.as_deref(), &ids, resolve_phase));
    let input = phase_input(args.number, args.name, args.goal, args.exit_criteria);
    let saved = plan.upsert_phase(project, id, input).await;
    Ok(map_app_result(saved, |phase| {
        text_ok(format!("id={}", short_id(phase.id())))
    }))
}

async fn delete_phase_tool(
    handler: &McpHandler,
    ctx: &RequestContext<RoleServer>,
    args: DeletePhaseArgs,
) -> Result<CallToolResult, McpError> {
    let scoped = take_plan!(coord_phases(handler, ctx).await?);
    let id = take_plan!(parsed_id(resolve_phase(&args.id, &scoped.2)));
    let reassign = take_plan!(optional_id(
        args.reassign_to.as_deref(),
        &scoped.2,
        resolve_phase
    ));
    Ok(map_app_result(
        scoped.0.delete_phase(scoped.1, id, reassign).await,
        |()| text_ok("phase deleted"),
    ))
}

async fn coord_nodes<'a>(
    handler: &'a McpHandler,
    ctx: &RequestContext<RoleServer>,
) -> Result<Result<(&'a PlanService, ProjectId, Vec<PlanNodeId>), CallToolResult>, McpError> {
    match coord_scope(handler, ctx)? {
        Err(err) => Ok(Err(err)),
        Ok((plan, project)) => {
            let ids = unwrap_tool(nodes_for(plan, project).await);
            Ok(ids.map(|ids| (plan, project, ids)))
        }
    }
}

async fn coord_phases<'a>(
    handler: &'a McpHandler,
    ctx: &RequestContext<RoleServer>,
) -> Result<Result<(&'a PlanService, ProjectId, Vec<PhaseId>), CallToolResult>, McpError> {
    let scoped = coord_scope(handler, ctx)?;
    match scoped {
        Err(err) => Ok(Err(err)),
        Ok((plan, project)) => {
            let ids = unwrap_tool(phases_for(plan, project).await);
            Ok(ids.map(|ids| (plan, project, ids)))
        }
    }
}

#[allow(clippy::result_large_err)]
fn optional_id<T>(
    raw: Option<&str>,
    ids: &[T],
    resolve: fn(&str, &[T]) -> Result<T, String>,
) -> Result<Option<T>, CallToolResult> {
    match raw.map(str::trim).filter(|value| !value.is_empty()) {
        None => Ok(None),
        Some(value) => parsed_id(resolve(value, ids)).map(Some),
    }
}

async fn mutate_edge(
    handler: &McpHandler,
    ctx: &RequestContext<RoleServer>,
    args: LinkNodesArgs,
    link: bool,
) -> Result<CallToolResult, McpError> {
    let (plan, project, ids) = take_plan!(coord_nodes(handler, ctx).await?);
    let from = take_plan!(parsed_id(resolve_node(&args.from, &ids)));
    let to = take_plan!(parsed_id(resolve_node(&args.to, &ids)));
    let edge = PlanEdge {
        from,
        to,
        kind: parse_edge_kind(&args.kind)?,
    };
    let result = if link {
        plan.link(project, edge).await
    } else {
        plan.unlink(project, edge).await
    };
    let label = if link { "linked" } else { "unlinked" };
    Ok(map_app_result(result, |()| text_ok(label)))
}
