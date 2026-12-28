//! rmcp server handler with coordinator and worker tool routers.

use crate::app::McpApp;
use crate::auth::{TokenRegistry, ToolsetKind};
use crate::tools::stubs;
use rmcp::{
    ServerHandler,
    handler::server::router::tool::ToolRouter,
    model::{Implementation, ProtocolVersion, ServerCapabilities, ServerConfig},
    tool_handler,
};
use std::sync::Arc;

mod agents_read;
mod attachments;
mod commands;
mod commands_access;
mod commands_output;
pub(crate) mod commands_secrets;
mod common;
mod coordinator;
mod forge_text;
mod memory;
mod memory_context;
mod memory_parse;
mod memory_records;
mod memory_scope;
mod message_target;
mod models;
mod plan;
mod plan_access;
mod plan_parse;
pub(crate) mod plan_task;
pub(crate) mod plan_write;
mod project_identity;
mod project_ops;
mod question_fmt;
mod question_shared;
mod role_model_reply;
mod rules;
mod secrets;
mod settings_parse;
mod storage;
mod task_read;
pub(crate) mod task_ref;
mod worker;
mod worker_review;

/// Shared rmcp imports for `#[tool]` handler modules (avoids duplicated use-blocks).
pub(crate) mod tool_prelude {
    pub(crate) use rmcp::{
        ErrorData as McpError, RoleServer, handler::server::wrapper::Parameters,
        model::CallToolResult, service::RequestContext, tool, tool_router,
    };
}

/// One MCP session handler bound to a toolset.
#[derive(Clone)]
pub(crate) struct McpHandler {
    tool_router: ToolRouter<Self>,
    /// Bearer registry shared with auth middleware.
    pub(crate) tokens: Arc<TokenRegistry>,
    /// Application services.
    pub(crate) app: McpApp,
}

impl McpHandler {
    /// Handler exposing the coordinator toolset.
    #[must_use]
    pub(crate) fn coordinator(tokens: Arc<TokenRegistry>, app: McpApp) -> Self {
        Self::with_router(tokens, app, Self::coordinator_tool_router())
    }

    /// Handler exposing the worker toolset.
    #[must_use]
    pub(crate) fn worker(tokens: Arc<TokenRegistry>, app: McpApp) -> Self {
        Self::with_router(tokens, app, Self::worker_tool_router())
    }

    /// Tool router of the worker toolset.
    pub(crate) fn worker_tool_router() -> ToolRouter<Self> {
        Self::common_router()
            + Self::task_read_router()
            + Self::attachments_router()
            + Self::memory_router()
            + Self::memory_write_router()
            + Self::memory_context_router()
            + Self::worker_router()
            + Self::withdraw_question_router()
            + Self::merge_queue_router()
            + Self::worker_review_router()
            + Self::commands_router()
            + Self::commands_output_router()
            + Self::storage_router()
            + Self::plan_read_router()
            + Self::rules_router()
            + Self::secrets_router()
            + stubs::worker_stubs()
    }

    /// Builds a handler for the given toolset kind.
    #[must_use]
    pub(crate) fn for_kind(kind: ToolsetKind, tokens: Arc<TokenRegistry>, app: McpApp) -> Self {
        match kind {
            ToolsetKind::Coordinator => Self::coordinator(tokens, app),
            ToolsetKind::Worker => Self::worker(tokens, app),
        }
    }

    /// Both toolsets on one router (role checks inside coordinator/worker tools).
    #[must_use]
    pub(crate) fn combined(tokens: Arc<TokenRegistry>, app: McpApp) -> Self {
        let tools =
            Self::coordinator_tool_router() + Self::worker_router() + Self::worker_review_router();
        Self::with_router(tokens, app, tools)
    }

    /// Tool router of the coordinator toolset.
    pub(crate) fn coordinator_tool_router() -> ToolRouter<Self> {
        Self::common_router()
            + Self::task_read_router()
            + Self::attachments_router()
            + Self::memory_router()
            + Self::memory_write_router()
            + Self::memory_context_router()
            + Self::secrets_router()
            + Self::memory_coord_router()
            + Self::coord_agents_router()
            + Self::coord_tasks_router()
            + Self::coord_overlaps_router()
            + Self::coord_preview_router()
            + Self::merge_queue_router()
            + Self::coord_merge_queue_router()
            + Self::coord_forge_router()
            + Self::coord_checkpoints_router()
            + Self::coord_permissions_router()
            + Self::coord_project_router()
            + Self::coord_feed_router()
            + Self::coord_autonomy_router()
            + Self::coord_settings_router()
            + Self::coord_templates_router()
            + Self::coord_tooling_router()
            + Self::coord_plan_import_router()
            + Self::coord_usage_router()
            + Self::coord_stats_router()
            + Self::coord_reviewer_router()
            + Self::project_ops_router()
            + Self::agents_read_router()
            + Self::models_router()
            + Self::commands_router()
            + Self::commands_output_router()
            + Self::commands_coord_router()
            + Self::storage_router()
            + Self::plan_read_router()
            + Self::plan_write_router()
            + Self::rules_router()
            + Self::rules_coord_router()
            + Self::coord_questions_router()
            + Self::coord_ask_user_router()
            + Self::withdraw_question_router()
            + stubs::coordinator_stubs()
    }

    fn with_router(tokens: Arc<TokenRegistry>, app: McpApp, tool_router: ToolRouter<Self>) -> Self {
        Self {
            tool_router,
            tokens,
            app,
        }
    }
}

#[allow(clippy::unused_async_trait_impl)] // generated by rmcp `tool_handler`
#[tool_handler(router = self.tool_router)]
impl ServerHandler for McpHandler {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::from_build_env())
            .with_protocol_version(ProtocolVersion::V_2024_11_05)
            .with_instructions(
                "Kolot Agent Space daemon MCP: tools call kas-app services; results are short text."
                    .to_string(),
            )
    }
}
