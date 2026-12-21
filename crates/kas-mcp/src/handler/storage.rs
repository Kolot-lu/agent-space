//! Storage and workspace MCP tools for coordinator and worker.

use crate::format::{
    app_err, format_cleanup_outcome, format_released, format_repo_sync, format_storage_report,
    map_app_result, text_err, text_ok,
};
use crate::handler::McpHandler;
use crate::handler::commands_secrets::parse_repo;
use crate::handler::tool_prelude::*;
use crate::resolve::caller_from_ctx;
use crate::tools::args::{
    CleanupItemsArg, CleanupStorageArgs, RequestWorkspaceArgs, WorkspaceRepoArgs,
};
use kas_domain::{Actor, CleanupOutcome, CleanupRequest, StorageItemId};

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
        workspace_text(self, &ctx, args.repo.as_deref(), |agent, repo| async move {
            self.app
                .agents()
                .request_workspace(agent, repo, args.branch)
                .await
                .map(|path| {
                    format!(
                        "{}\nwork in this path; your session was not restarted",
                        path.display()
                    )
                })
        })
        .await
    }

    /// Detaches the caller's worktree.
    #[tool(description = RELEASE_WS_DESC)]
    async fn release_workspace(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<WorkspaceRepoArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        let repo = match parse_repo(args.repo.as_deref()) {
            Ok(id) => id,
            Err(message) => return Ok(text_err(message)),
        };
        let released = self
            .app
            .agents()
            .release_workspace(caller.agent_id, repo)
            .await;
        Ok(map_app_result(released, |items| {
            text_ok(format_released(&items))
        }))
    }

    /// Fast-forwards the caller's worktree.
    #[tool(description = SYNC_WS_DESC)]
    async fn sync_workspace(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<WorkspaceRepoArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        let selected = parse_repo(args.repo.as_deref());
        let repo = match selected {
            Ok(id) => id,
            Err(message) => return Ok(text_err(message)),
        };
        Ok(map_app_result(
            self.app
                .agents()
                .sync_workspace(caller.agent_id, repo)
                .await,
            |outcomes| text_ok(format_repo_sync(&outcomes)),
        ))
    }
}

async fn workspace_text<F, Fut>(
    handler: &McpHandler,
    ctx: &RequestContext<RoleServer>,
    repo: Option<&str>,
    run: F,
) -> Result<CallToolResult, McpError>
where
    F: FnOnce(kas_domain::AgentId, Option<kas_domain::RepoId>) -> Fut,
    Fut: std::future::Future<Output = kas_app::AppResult<String>>,
{
    let caller = caller_from_ctx(ctx, &handler.tokens)?;
    let repo = match parse_repo(repo) {
        Ok(id) => id,
        Err(message) => return Ok(text_err(message)),
    };
    Ok(map_app_result(run(caller.agent_id, repo).await, text_ok))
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
