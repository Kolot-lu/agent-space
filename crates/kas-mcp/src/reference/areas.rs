//! Grouping of tool routers into documentation areas.

use crate::handler::McpHandler;
use rmcp::handler::server::router::tool::ToolRouter;

type RouterFn = fn() -> ToolRouter<McpHandler>;

/// One documentation section: a title, a one-line intro and the routers it covers.
pub(super) struct Area {
    pub(super) title: &'static str,
    pub(super) intro: &'static str,
    pub(super) routers: &'static [RouterFn],
}

/// Title and intro for tools that belong to no listed area (keeps new routers visible).
pub(super) const OTHER: (&str, &str) = ("Other tools", "Tools not yet assigned to an area.");

/// Areas in document order.
pub(super) const AREAS: &[Area] = &[
    Area {
        title: "Session and messaging",
        intro: "Identify the caller, list agents, exchange messages and load skills.",
        routers: &[McpHandler::common_router],
    },
    Area {
        title: "Worker task flow",
        intro: "What a worker uses to read its task, report progress, ask questions and finish.",
        routers: &[
            McpHandler::worker_router,
            McpHandler::withdraw_question_router,
            McpHandler::worker_review_router,
        ],
    },
    Area {
        title: "Tasks",
        intro: "Read, create, assign and follow tasks; detect overlapping work.",
        routers: &[
            McpHandler::task_read_router,
            McpHandler::coord_tasks_router,
            McpHandler::coord_overlaps_router,
        ],
    },
    Area {
        title: "Plan",
        intro: "Read and edit the project plan.",
        routers: &[
            McpHandler::plan_read_router,
            McpHandler::plan_write_router,
            McpHandler::coord_plan_import_router,
        ],
    },
    Area {
        title: "Agents and models",
        intro: "Start and manage agents, and choose their provider and model.",
        routers: &[
            McpHandler::coord_agents_router,
            McpHandler::agents_read_router,
            McpHandler::models_router,
        ],
    },
    Area {
        title: "Questions and permissions",
        intro: "Ask the user, answer agent questions and permission requests.",
        routers: &[
            McpHandler::coord_questions_router,
            McpHandler::coord_ask_user_router,
            McpHandler::coord_permissions_router,
        ],
    },
    Area {
        title: "Memory",
        intro: "Search, read and write the project memory.",
        routers: &[
            McpHandler::memory_router,
            McpHandler::memory_write_router,
            McpHandler::memory_context_router,
            McpHandler::memory_coord_router,
        ],
    },
    Area {
        title: "Rules",
        intro: "Project rules that agents follow.",
        routers: &[McpHandler::rules_router, McpHandler::rules_coord_router],
    },
    Area {
        title: "Merge queue and review",
        intro: "Queue finished work for merging, review it and sync with the forge.",
        routers: &[
            McpHandler::merge_queue_router,
            McpHandler::coord_merge_queue_router,
            McpHandler::coord_forge_router,
            McpHandler::coord_reviewer_router,
        ],
    },
    Area {
        title: "Checkpoints",
        intro: "Save, inspect and roll back task state.",
        routers: &[McpHandler::coord_checkpoints_router],
    },
    Area {
        title: "Commands",
        intro: "Run project commands and read their output.",
        routers: &[
            McpHandler::commands_router,
            McpHandler::commands_output_router,
            McpHandler::commands_coord_router,
        ],
    },
    Area {
        title: "Storage and attachments",
        intro: "Shared files and attachments.",
        routers: &[McpHandler::storage_router, McpHandler::attachments_router],
    },
    Area {
        title: "Secrets",
        intro: "Named secrets that agents use without seeing the values.",
        routers: &[McpHandler::secrets_router],
    },
    Area {
        title: "Project and settings",
        intro: "Project identity, isolation, settings, autonomy, templates and tooling.",
        routers: &[
            McpHandler::coord_project_router,
            McpHandler::project_ops_router,
            McpHandler::coord_settings_router,
            McpHandler::coord_autonomy_router,
            McpHandler::coord_templates_router,
            McpHandler::coord_tooling_router,
        ],
    },
    Area {
        title: "Feed, usage and statistics",
        intro: "Activity feed, account usage and project statistics.",
        routers: &[
            McpHandler::coord_feed_router,
            McpHandler::coord_usage_router,
            McpHandler::coord_stats_router,
        ],
    },
    Area {
        title: "Preview",
        intro: "Preview running work.",
        routers: &[McpHandler::coord_preview_router],
    },
];
