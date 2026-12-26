//! Coordinator MCP tools `import_plan` and `reconcile_plan`.

use crate::format::{app_err, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use kas_app::{PlanImportRequest, PlanMismatch};
use kas_domain::{ChangeAuthor, Outline, ParseHints};
use schemars::JsonSchema;
use serde::Deserialize;
use std::fmt::Write as _;

const UNAVAILABLE: &str = "plan import is not available";
const MAX_LISTED: usize = 50;

/// Optional hints for unusual plan layouts.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub(crate) struct HintsArgs {
    /// Heading level (1-6) whose headings are phases.
    #[serde(default)]
    phase_level: Option<u8>,
    /// Text (case-insensitive); headings containing it are phases.
    #[serde(default)]
    phase_pattern: Option<String>,
    /// Heading level whose headings are top-level areas.
    #[serde(default)]
    area_level: Option<u8>,
    /// Heading level whose headings are modules.
    #[serde(default)]
    module_level: Option<u8>,
    /// Extra words that mean done.
    #[serde(default)]
    done_words: Vec<String>,
    /// Extra words that mean todo.
    #[serde(default)]
    todo_words: Vec<String>,
    /// Headings containing one of these are skipped with their content.
    #[serde(default)]
    ignore_sections: Vec<String>,
    /// Files whose path contains one of these are skipped.
    #[serde(default)]
    ignore_files: Vec<String>,
}

/// `import_plan` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ImportPlanArgs {
    /// Plan files, repo-relative (`repo:path` in multi-repo projects). `.md`, `.markdown`,
    /// `.txt` only. The daemon reads them itself.
    #[serde(default)]
    files: Vec<String>,
    /// Preview only: nothing is stored.
    #[serde(default)]
    dry_run: Option<bool>,
    /// Parse hints, to re-run a dry run when the preview looks wrong.
    #[serde(default)]
    hints: Option<HintsArgs>,
    /// A structure you built yourself instead of `files`: `{"phases":[{"number":1,"name":"..",
    /// "source":{"file":"docs/PLAN.md","line":3},"entries":[ENTRY]}],"entries":[ENTRY]}` where
    /// ENTRY = `{"title":"..","status":"todo|in_progress|done","text":"..","source":{"file":..,
    /// "line":..},"paths":[],"symbols":[],"keys":[],"children":[ENTRY]}`. An entry with children
    /// is a node, one without is a task.
    #[serde(default)]
    outline: Option<serde_json::Value>,
}

/// `reconcile_plan` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ReconcilePlanArgs {
    /// A plan node or phase id (or its first characters); empty checks everything.
    #[serde(default)]
    scope: Option<String>,
}

fn hints_of(args: Option<HintsArgs>) -> ParseHints {
    let Some(h) = args else {
        return ParseHints::default();
    };
    ParseHints {
        phase_level: h.phase_level,
        phase_pattern: h.phase_pattern,
        area_level: h.area_level,
        module_level: h.module_level,
        done_words: h.done_words,
        todo_words: h.todo_words,
        ignore_sections: h.ignore_sections,
        ignore_files: h.ignore_files,
    }
}

fn format_mismatches(items: &[PlanMismatch]) -> String {
    if items.is_empty() {
        return "No mismatches.".to_owned();
    }
    let mut lines = vec![format!("Mismatches: {}", items.len())];
    for item in items.iter().take(MAX_LISTED) {
        lines.push(format!("- {}", item.line()));
    }
    if items.len() > MAX_LISTED {
        lines.push(format!("… {} more", items.len() - MAX_LISTED));
    }
    lines.join("\n")
}

/// Writer check plus the import service, or an early "unavailable" answer.
macro_rules! plan_ctx {
    ($handler:expr, $ctx:expr) => {{
        let caller = coord_writer!($handler, $ctx);
        let Some(service) = $handler.app.plan_import() else {
            return Ok(text_err(UNAVAILABLE));
        };
        (caller, service)
    }};
}

#[tool_router(router = coord_plan_import_router, vis = "pub(crate)")]
impl McpHandler {
    /// Loads an existing plan from markdown files (or an outline) as one undoable change.
    #[tool(
        description = "Import an existing plan from .md files: phases, areas/modules, tasks with statuses, each keeping its source file:line, checked against the code map and git history. Flow: dry_run first (short preview + quality warnings) -> hints or outline if the preview looks wrong -> apply (one Safe changeset, undoable) -> reconcile_plan -> fix exceptions with the upsert tools. Never paste plan text; give file paths."
    )]
    async fn import_plan(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ImportPlanArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (caller, service) = plan_ctx!(self, ctx);
        let outline = match args.outline {
            Some(value) => match serde_json::from_value::<Outline>(value) {
                Ok(outline) => Some(outline),
                Err(err) => return Ok(text_err(format!("outline is not valid: {err}"))),
            },
            None => None,
        };
        let request = PlanImportRequest {
            files: args.files,
            hints: hints_of(args.hints),
            outline,
            dry_run: args.dry_run.unwrap_or(false),
        };
        let author = ChangeAuthor::Agent {
            agent: caller.agent_id,
        };
        match service.import(caller.project_id, author, request).await {
            Ok(outcome) => {
                let mut text = outcome.preview;
                match outcome.changeset {
                    Some(id) => {
                        let short: String = id.to_string().chars().take(8).collect();
                        let _ = write!(
                            text,
                            "\nApplied as changeset {short} (undo it in Changes). Next: reconcile_plan."
                        );
                    }
                    None => text.push_str("\nDry run: nothing stored."),
                }
                Ok(text_ok(text))
            }
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Re-checks imported statuses and lists only the mismatches.
    #[tool(
        description = "Re-check imported plan items against the code map and git history. Returns only mismatches (marked done but looks missing, marked todo but looks done), at most 50. Optional scope: a plan node or phase id."
    )]
    async fn reconcile_plan(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ReconcilePlanArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (caller, service) = plan_ctx!(self, ctx);
        let scope = args.scope.as_deref().filter(|s| !s.trim().is_empty());
        match service.reconcile(caller.project_id, scope).await {
            Ok(items) => Ok(text_ok(format_mismatches(&items))),
            Err(err) => Ok(app_err(&err)),
        }
    }
}
