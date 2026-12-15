//! Tools that are declared but not available yet: they answer with a short "not implemented" text.

use crate::handler::McpHandler;
use rmcp::{
    handler::server::common::schema_for_empty_input,
    handler::server::router::tool::{ToolRoute, ToolRouter},
    model::{CallToolResult, ContentBlock, Tool},
};

const COORDINATOR_STUBS: &[&str] = &[
    "get_plan_overview",
    "get_plan_node",
    "get_phase",
    "get_progress",
    "upsert_plan_node",
    "link_nodes",
    "upsert_phase",
    "list_models",
    "get_system_load",
    "list_secrets",
    "run_command",
    "command_status",
    "command_output",
    "kill_command",
    "list_commands",
    "get_output",
    "list_questions",
    "answer_question",
    "escalate_question",
    "import_plan",
    "reconcile_plan",
    "get_agent_activity",
    "list_mcp_servers",
    "request_mcp_server",
    "get_project_settings",
    "propose_settings_change",
    "onboard_project",
    "get_onboarding_findings",
    "changeset_status",
    "undo_change",
    "list_skills",
    "get_skill",
    "attach_skill",
    "get_code_map",
    "get_module_summary",
    "search_memory",
    "get_task_context",
    "remember",
    "supersede",
];

const WORKER_STUBS: &[&str] = &[
    "get_plan_overview",
    "get_plan_node",
    "get_phase",
    "get_progress",
    "get_system_load",
    "list_secrets",
    "run_command",
    "command_status",
    "command_output",
    "kill_command",
    "list_commands",
    "get_my_settings",
    "get_skill",
    "get_code_map",
    "get_module_summary",
    "search_memory",
    "get_task_context",
    "remember",
    "supersede",
];

/// Stub tool router for the coordinator toolset.
#[must_use]
pub(crate) fn coordinator_stubs() -> ToolRouter<McpHandler> {
    stub_router(COORDINATOR_STUBS)
}

/// Stub tool router for the worker toolset.
#[must_use]
pub(crate) fn worker_stubs() -> ToolRouter<McpHandler> {
    stub_router(WORKER_STUBS)
}

fn stub_router(names: &[&'static str]) -> ToolRouter<McpHandler> {
    let mut router = ToolRouter::new();
    // Empty `{}` schemas break Claude's tools/list (MCP requires root `"type":"object"`).
    let empty_object = schema_for_empty_input();
    for name in names {
        let tool_name = *name;
        router.add_route(ToolRoute::new_dyn(
            Tool::new(
                tool_name,
                format!("Not implemented yet: {tool_name}"),
                empty_object.clone(),
            ),
            move |_ctx| {
                Box::pin(async move {
                    Ok(CallToolResult::success(vec![ContentBlock::text(format!(
                        "not implemented: {tool_name}"
                    ))])
                    .into())
                })
            },
        ));
    }
    router
}
