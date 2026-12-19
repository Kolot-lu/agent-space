//! Storage and workspace MCP tools for coordinator and worker.

use crate::format::{
    app_err, format_cleanup_outcome, format_storage_report, format_sync_outcome, map_app_result,
    text_err, text_ok,
};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::caller_from_ctx;
use crate::tools::args::{CleanupItemsArg, CleanupStorageArgs, RequestWorkspaceArgs};
use kas_domain::{Actor, CleanupOutcome, CleanupRequest, RepoId, StorageItemId};

const GET_STORAGE_DESC: &str = "Show this project's storage totals and the largest items. Keep items are never deleted by an agent.";
const CLEANUP_DESC: &str = "Remove free or auto storage items. Keep items are never deleted by an agent; they are sent for user approval.";
const REQUEST_WS_DESC: &str =
    "Create or return your worktree in the project zone. The live session is not restarted.";
const RELEASE_WS_DESC: &str = "Give back your worktree without deleting files.";
const SYNC_WS_DESC: &str =
    "Fast-forward your worktree onto the default branch. History is never rewritten.";

#[tool_router(router = storage_router, vis = "pub(crate)")]
impl McpHandler {
    /// Cached storage report for the caller's project.
    #[tool(description = GET_STORAGE_DESC)]
    async fn get_storage(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        let now = self.app.deps().clock.now();
        Ok(map_app_result(
            self.app.storage().report(caller.project_id).await,
            |report| text_ok(format_storage_report(&report, now)),
        ))
    }

    /// Cleanup as the calling agent.
    #[tool(description = CLEANUP_DESC)]
    async fn cleanup_storage(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<CleanupStorageArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        let requests = match parse_cleanup_requests(args.items) {
            Ok(requests) => requests,
            Err(message) => return Ok(text_err(message)),
        };
        match cleanup_as_agent(self, caller.project_id, caller.agent_id, requests).await {
            Ok(outcome) => Ok(text_ok(format_cleanup_outcome(&outcome))),
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Creates or returns the caller's worktree.
    #[tool(description = REQUEST_WS_DESC)]
    async fn request_workspace(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<RequestWorkspaceArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        let repo = match args.repo.as_deref() {
            Some(raw) => match raw.parse::<RepoId>() {
                Ok(id) => Some(id),
                Err(_) => return Ok(text_err("error: invalid repo id")),
            },
            None => None,
        };
        Ok(map_app_result(
            self.app
                .agents()
                .request_workspace(caller.agent_id, repo, args.branch)
                .await,
            |path| {
                text_ok(format!(
                    "{}\nwork in this path; your session was not restarted",
                    path.display()
                ))
            },
        ))
    }

    /// Detaches the caller's worktree.
    #[tool(description = RELEASE_WS_DESC)]
    async fn release_workspace(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        Ok(map_app_result(
            self.app.agents().release_workspace(caller.agent_id).await,
            |()| text_ok("workspace released"),
        ))
    }

    /// Fast-forwards the caller's worktree.
    #[tool(description = SYNC_WS_DESC)]
    async fn sync_workspace(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        Ok(map_app_result(
            self.app.agents().sync_workspace(caller.agent_id).await,
            |outcome| text_ok(format_sync_outcome(outcome)),
        ))
    }
}

async fn cleanup_as_agent(
    handler: &McpHandler,
    project: kas_domain::ProjectId,
    agent: kas_domain::AgentId,
    requests: Vec<CleanupRequest>,
) -> kas_app::AppResult<CleanupOutcome> {
    let mut merged = CleanupOutcome::default();
    for request in requests {
        let outcome = handler
            .app
            .storage()
            .cleanup(project, request, Actor::Agent(agent), false)
            .await?;
        merge_outcome(&mut merged, outcome);
    }
    Ok(merged)
}

fn parse_cleanup_requests(items: CleanupItemsArg) -> Result<Vec<CleanupRequest>, String> {
    match items {
        CleanupItemsArg::Named(name) => match name.as_str() {
            "all_free" => Ok(vec![CleanupRequest::AllFree]),
            "all_free_and_auto" => Ok(vec![CleanupRequest::AllFreeAndAuto]),
            other => Err(format!(
                "error: items must be ids, all_free or all_free_and_auto (got `{other}`)"
            )),
        },
        CleanupItemsArg::Ids(ids) => {
            if ids.is_empty() {
                return Err("error: items must not be empty".into());
            }
            ids.into_iter()
                .map(|id| {
                    id.parse::<StorageItemId>()
                        .map(CleanupRequest::Item)
                        .map_err(|_| format!("error: invalid storage item id `{id}`"))
                })
                .collect()
        }
    }
}

fn merge_outcome(into: &mut CleanupOutcome, extra: CleanupOutcome) {
    into.removed.extend(extra.removed);
    into.freed_bytes = into.freed_bytes.saturating_add(extra.freed_bytes);
    into.kept.extend(extra.kept);
    into.needs_approval.extend(extra.needs_approval);
}
