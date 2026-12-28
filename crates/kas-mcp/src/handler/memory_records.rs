//! Memory write tools: `remember` (both toolsets) and coordinator `supersede` / `retire_memory`.

use super::memory_parse::{parse_record_links, parse_remember_kind};
use crate::format::{map_app_result, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{caller_from_ctx, parse_memory_record_id, require_coord_caller};
use crate::tools::args::{RememberArgs, RetireMemoryArgs, SupersedeArgs};
use kas_domain::{NewRecord, Sender};

#[tool_router(router = memory_write_router, vis = "pub(crate)")]
impl McpHandler {
    /// Saves a new authored record and returns its id.
    #[tool(description = "Remember a project fact (kind, title, body, tags?, links?)")]
    async fn remember(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<RememberArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        let kind = match parse_remember_kind(&args.kind)? {
            Ok(kind) => kind,
            Err(message) => return Ok(text_err(message)),
        };
        let links = parse_record_links(&self.app, caller.project_id, &args.links).await?;
        Ok(map_app_result(
            self.app
                .memory()
                .remember(
                    caller.project_id,
                    Sender::Agent {
                        id: caller.agent_id,
                    },
                    NewRecord {
                        kind,
                        title: args.title,
                        body: args.body,
                        tags: args.tags,
                        links,
                    },
                )
                .await,
            |record| text_ok(record.id().to_string()),
        ))
    }
}

#[tool_router(router = memory_coord_router, vis = "pub(crate)")]
impl McpHandler {
    /// Replaces a live record with a successor body. Coordinator only.
    #[tool(description = "Supersede a memory record with a new body")]
    async fn supersede(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<SupersedeArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let id = parse_memory_record_id(&args.record_id)?;
        Ok(map_app_result(
            self.app
                .memory()
                .supersede(
                    caller.project_id,
                    id,
                    args.new_body,
                    Sender::Agent {
                        id: caller.agent_id,
                    },
                )
                .await,
            |record| text_ok(record.id().to_string()),
        ))
    }

    /// Withdraws an active or proposed record. Coordinator only.
    #[tool(description = "Retire a memory record")]
    async fn retire_memory(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<RetireMemoryArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let id = parse_memory_record_id(&args.record_id)?;
        Ok(map_app_result(
            self.app.memory().retire(caller.project_id, id).await,
            |record| text_ok(record.id().to_string()),
        ))
    }
}
