//! Budgeted command output MCP tools (keeps `commands.rs` under 300 lines).

use crate::format::{app_err, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::commands_access::{ready_visible, visible_id};
use crate::handler::tool_prelude::*;
use crate::resolve::{caller_from_ctx, project_scope};
use crate::tools::args::{CommandOutputArgs, ReadCommandOutputArgs, SearchCommandOutputArgs};
use kas_app::ProjectScope;
use kas_app::ports::RunLogLine;
use kas_domain::CommandRun;
use std::fmt::Write as _;

/// Default trailing lines for `command_output`.
pub(crate) const DEFAULT_OUTPUT_TAIL: usize = 40;
/// Hard cap on lines returned by output / read tools.
pub(crate) const MAX_OUTPUT_LINES: usize = 400;
/// Byte budget for MCP command-output replies.
pub(crate) const OUTPUT_BUDGET: usize = 8192;

const OUTPUT_DESC: &str =
    "Trailing output lines for a command run (own runs for workers; default tail 40, max 400).";
const SEARCH_DESC: &str =
    "Search a command run log (case-insensitive substring; own runs for workers).";
const READ_DESC: &str =
    "Read a page of numbered lines from a command run log (own runs for workers; max 400).";

macro_rules! ok_or_tool {
    ($expr:expr) => {{
        match $expr {
            Ok(value) => value,
            Err(err) => return Ok(app_err(&err)),
        }
    }};
}

#[tool_router(router = commands_output_router, vis = "pub(crate)")]
impl McpHandler {
    /// Returns trailing output lines for one visible run.
    #[tool(description = OUTPUT_DESC)]
    async fn command_output(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<CommandOutputArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (caller, id, run) = ready_visible!(visible_id(self, &ctx, &args.id, caller_from_ctx));
        let tail = args
            .tail
            .map_or(DEFAULT_OUTPUT_TAIL, |value| value as usize)
            .min(MAX_OUTPUT_LINES);
        let scope = project_scope(&caller);
        let size = self.app.commands().log_size(scope, id).unwrap_or_default();
        let from = size
            .lines
            .saturating_sub(tail as u64)
            .saturating_add(1)
            .max(1);
        let lines = ok_or_tool!(self.app.commands().read_log(scope, id, from, tail));
        let body = format_output_page(&run, lines, size.lines);
        counted_reply(self, scope, id, &run, body).await
    }

    /// Searches the run log for a substring.
    #[tool(description = SEARCH_DESC)]
    async fn search_command_output(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<SearchCommandOutputArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (caller, id, run) = ready_visible!(visible_id(self, &ctx, &args.id, caller_from_ctx));
        if args.query.trim().is_empty() {
            return Ok(text_err("error: query must not be empty"));
        }
        let max_hits = args.max_hits.map_or(20, |v| v as usize).min(100);
        let context = args.context.map_or(1, |v| v as usize).min(5);
        let scope = project_scope(&caller);
        let hits = ok_or_tool!(self.app.commands().search_log_context(
            scope,
            id,
            &args.query,
            max_hits,
            context,
        ));
        let body = format_search(&hits, &args.query);
        counted_reply(self, scope, id, &run, cap_budget(&body)).await
    }

    /// Reads a numbered page from the run log.
    #[tool(description = READ_DESC)]
    async fn read_command_output(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ReadCommandOutputArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (caller, id, run) = ready_visible!(visible_id(self, &ctx, &args.id, caller_from_ctx));
        let count = args.lines.map_or(100, |v| v as usize).min(MAX_OUTPUT_LINES);
        let from = u64::from(args.from.max(1));
        let scope = project_scope(&caller);
        let lines = ok_or_tool!(self.app.commands().read_log(scope, id, from, count));
        counted_reply(self, scope, id, &run, format_read_page(&lines)).await
    }
}

async fn counted_reply(
    handler: &McpHandler,
    scope: ProjectScope,
    id: kas_domain::CommandId,
    run: &CommandRun,
    body: String,
) -> Result<CallToolResult, McpError> {
    let reply = remask(handler, run, body).await;
    handler
        .app
        .commands()
        .note_delivered(scope, id, reply.len() as u64)
        .await;
    Ok(text_ok(reply))
}

async fn remask(handler: &McpHandler, run: &CommandRun, body: String) -> String {
    handler
        .app
        .commands()
        .remask_lines(run.project(), vec![body])
        .await
        .pop()
        .unwrap_or_default()
}

fn format_output_page(run: &CommandRun, lines: Vec<RunLogLine>, total: u64) -> String {
    if lines.is_empty() {
        return "(no output)".to_owned();
    }
    let earlier = total.saturating_sub(lines.iter().filter(|l| l.number > 0).count() as u64);
    let mut out: Vec<String> = lines
        .into_iter()
        .filter(|l| l.number > 0)
        .map(|l| l.text)
        .collect();
    if earlier > 0 {
        out.push(format!(
            "… {earlier} earlier lines: search_command_output / read_command_output (\"{}\")",
            run.id()
        ));
    }
    cap_budget(&out.join("\n"))
}

fn format_read_page(lines: &[RunLogLine]) -> String {
    if lines.is_empty() {
        return "(no output)".to_owned();
    }
    cap_budget(&numbered_lines(lines.iter()))
}

fn format_search(hits: &[RunLogLine], query: &str) -> String {
    if hits.iter().all(|l| l.number == 0) {
        return format!("0 hits for `{query}` — try a broader query");
    }
    numbered_lines(hits.iter())
}

fn numbered_lines<'a>(lines: impl Iterator<Item = &'a RunLogLine>) -> String {
    lines
        .map(|line| {
            if line.number == 0 {
                line.text.clone()
            } else {
                format!("L{}: {}", line.number, line.text)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn cap_budget(text: &str) -> String {
    let mut cut = kas_domain::truncate_bytes(text, OUTPUT_BUDGET);
    if cut.len() < text.len() {
        cut.push_str("\n… truncated: search_command_output / read_command_output");
    }
    cut
}

/// Adds log size to a `command_status` body.
pub(crate) fn append_log_status(handler: &McpHandler, run: &CommandRun, body: &mut String) {
    let Ok(size) = handler
        .app
        .commands()
        .log_size(ProjectScope::Project(run.project()), run.id())
    else {
        return;
    };
    let human = format_bytes(size.bytes);
    let _ = write!(body, "\nlog: {} lines, {human}", size.lines);
}

fn format_bytes(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = 1024 * 1024;
    if bytes < KIB {
        format!("{bytes} B")
    } else if bytes < MIB {
        format!("{} KiB", bytes / KIB)
    } else {
        format!("{} MiB", bytes / MIB)
    }
}
