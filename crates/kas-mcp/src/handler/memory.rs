//! Shared memory read tools for coordinator and worker.

use super::memory_parse::{memory_query, parse_search_kinds};
use crate::format::{
    OVERVIEW_CODE_MAP_BUDGET, app_err, format_code_map, format_memory_record,
    format_module_summary, format_project_memory_overview, format_project_overview,
    format_search_results, format_summary_pending, map_app_result, text_err, text_ok,
};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{caller_from_ctx, parse_memory_record_id};
use crate::tools::args::{
    GetCodeMapArgs, GetMemoryRecordArgs, GetModuleSummaryArgs, SearchMemoryArgs,
};
use kas_app::AppError;

#[tool_router(router = memory_router, vis = "pub(crate)")]
impl McpHandler {
    /// Project overview plus cached summary and the top of the code map.
    #[tool(description = "Project overview, cached summary and top of the code map")]
    async fn get_project_overview(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        let project = match self.app.projects().get(caller.project_id).await {
            Ok(project) => project,
            Err(err) => return Ok(app_err(&err)),
        };
        let overview = match self
            .app
            .memory()
            .module_summary(caller.project_id, "")
            .await
        {
            Ok(view) => {
                if view.stale {
                    self.app.memory().request_summary(caller.project_id, "");
                }
                Some(view)
            }
            Err(AppError::NotFound { .. }) => {
                self.app.memory().request_summary(caller.project_id, "");
                None
            }
            Err(err) => return Ok(app_err(&err)),
        };
        let map = match self
            .app
            .memory()
            .code_map(caller.project_id, None, OVERVIEW_CODE_MAP_BUDGET)
            .await
        {
            Ok(slice) => slice,
            Err(err) => return Ok(app_err(&err)),
        };
        let mut text = format_project_memory_overview(
            &format_project_overview(&project),
            overview.as_ref(),
            &map,
        );
        if overview.is_none() {
            text = format!("{text}\n{}", format_summary_pending(""));
        }
        Ok(text_ok(text))
    }

    /// Ranked code-map signatures within a token budget.
    #[tool(description = "Ranked code-map signatures (path?, budget_tokens?)")]
    async fn get_code_map(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<GetCodeMapArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        let path = args
            .path
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        Ok(map_app_result(
            self.app
                .memory()
                .code_map(caller.project_id, path, args.budget_tokens.unwrap_or(0))
                .await,
            |slice| text_ok(format_code_map(&slice)),
        ))
    }

    /// Cached module summary, or a missing-summary note.
    #[tool(description = "Module summary text for a repo-relative path")]
    async fn get_module_summary(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<GetModuleSummaryArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        let path = args.path.trim();
        match self
            .app
            .memory()
            .module_summary(caller.project_id, path)
            .await
        {
            Ok(view) => {
                if view.stale {
                    self.app.memory().request_summary(caller.project_id, path);
                }
                Ok(text_ok(format_module_summary(&view)))
            }
            Err(AppError::NotFound {
                entity: "module summary",
                ..
            }) => {
                self.app.memory().request_summary(caller.project_id, path);
                Ok(text_ok(format_summary_pending(path)))
            }
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Hybrid or keyword-only memory search.
    #[tool(description = "Search project memory (query, kinds?, path?, limit?)")]
    async fn search_memory(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<SearchMemoryArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        let kinds = match parse_search_kinds(args.kinds.as_deref()) {
            Ok(kinds) => kinds,
            Err(message) => return Ok(text_err(message)),
        };
        let query = memory_query(args.query, kinds, args.path, args.limit);
        Ok(map_app_result(
            self.app.memory().search(caller.project_id, query).await,
            |results| text_ok(format_search_results(&results)),
        ))
    }

    /// Full authored memory record in the caller's project.
    #[tool(description = "Get a memory record by id")]
    async fn get_memory_record(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<GetMemoryRecordArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        let id = parse_memory_record_id(&args.id)?;
        Ok(map_app_result(
            self.app.memory().record(caller.project_id, id).await,
            |record| text_ok(format_memory_record(&record)),
        ))
    }
}
