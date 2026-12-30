//! Command-queue MCP tools shared by coordinator and worker, plus coordinator-only controls.

use crate::auth::ToolsetKind;
use crate::format::{
    app_err, format_command_progress, format_command_run, format_command_status_line,
    format_system_load, map_app_result, text_err, text_lines_or_empty, text_ok,
};
use crate::handler::McpHandler;
use crate::handler::commands_access::{
    caller_and_id, killer_for, ready_visible, visible_id, visible_run,
};
use crate::handler::tool_prelude::*;
use crate::resolve::{
    caller_from_ctx, parse_agent_id, parse_command_class, parse_wait_mode, project_scope,
    require_coord_caller,
};
use crate::tools::args::{
    CommandRefArgs, KillCommandArgs, ListCommandsArgs, RunCommandArgs, SetCommandLimitsArgs,
};
use kas_app::CommandFilter;
use kas_domain::{CommandRun, CommandStatus, Killer};

const RUN_COMMAND_DESC: &str = "Run a command through the device queue (argv, description?, cwd?, class?, wait?=notify, env?, secrets?, secret_env?, secret_repo?). Always give description: one plain line (up to 80 characters) saying what the command is for, such as 'Full check of the Providers page change'; the user reads it on the Commands page. Use wait=notify for tests/e2e/builds, then end the turn — the result arrives as a message. Check get_system_load before starting several.";
const GET_LOAD_DESC: &str =
    "Sample RAM/CPU and the heavy-command queue. Check before starting several run_command calls.";
const STATUS_DESC: &str =
    "Command status, progress, elapsed time and log size for one run id (own runs for workers).";
const KILL_DESC: &str =
    "Kill a running command tree (own runs for workers; any run in the project for coordinators).";
const LIST_DESC: &str =
    "List active (and optionally finished) command runs. Workers see only their own.";

#[tool_router(router = commands_router, vis = "pub(crate)")]
impl McpHandler {
    /// Samples load and heavy-queue pressure.
    #[tool(description = GET_LOAD_DESC)]
    async fn get_system_load(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let _caller = caller_from_ctx(&ctx, &self.tokens)?;
        Ok(text_ok(load_text(self).await))
    }

    /// Enqueues or starts a command for the calling agent.
    #[tool(description = RUN_COMMAND_DESC)]
    async fn run_command(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<RunCommandArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        if args.argv.is_empty() {
            return Ok(text_err("error: argv must not be empty"));
        }
        let class = parse_command_class(args.class.as_deref())?;
        let wait = parse_wait_mode(args.wait.as_deref())?;
        let secrets = match super::commands_secrets::resolve_run_secrets(self, &caller, &args).await
        {
            super::commands_secrets::RunSecrets::Ready(secrets) => secrets,
            super::commands_secrets::RunSecrets::Message(message) => {
                return Ok(text_err(message));
            }
            super::commands_secrets::RunSecrets::App(err) => return Ok(app_err(&err)),
        };
        // Running a command on its task is work on it: a todo task starts here.
        let _ = self
            .app
            .tasks()
            .start_current(caller.project_id, caller.agent_id)
            .await;
        // A lookup that fails only leaves the run without a task.
        let task =
            super::memory_context::current_task_id(&self.app, caller.project_id, caller.agent_id)
                .await
                .ok()
                .flatten();
        let result = self
            .app
            .commands()
            .run(super::commands_secrets::run_request(
                &caller, args, class, wait, secrets, task,
            ))
            .await;
        Ok(map_app_result(result, |run| {
            text_ok(format!(
                "id={} {}",
                run.id(),
                format_command_status_line(&run)
            ))
        }))
    }

    /// Returns status/progress for one visible run.
    #[tool(description = STATUS_DESC)]
    async fn command_status(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<CommandRefArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (caller, id) = caller_and_id(self, &ctx, &args.id)?;
        Ok(match visible_run(self, &caller, id) {
            Ok(run) => text_ok(status_text(self, &run)),
            Err(err) => app_err(&err),
        })
    }

    /// Kills a visible running command.
    #[tool(description = KILL_DESC)]
    async fn kill_command(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<KillCommandArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (caller, id, _) = ready_visible!(visible_id(self, &ctx, &args.id, caller_from_ctx));
        let reason = args
            .reason
            .unwrap_or_else(|| "killed via kill_command".to_owned());
        Ok(map_app_result(
            self.app
                .commands()
                .kill(project_scope(&caller), id, killer_for(&caller), reason)
                .await,
            |run| text_ok(format_command_run(&run)),
        ))
    }

    /// Lists visible command runs.
    #[tool(description = LIST_DESC)]
    async fn list_commands(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ListCommandsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        let agent = match caller.toolset {
            ToolsetKind::Worker => Some(caller.agent_id),
            ToolsetKind::Coordinator => match args.agent.as_deref() {
                Some(raw) => Some(parse_agent_id(raw)?),
                None => None,
            },
        };
        let runs = self.app.commands().list(CommandFilter {
            project: Some(caller.project_id),
            agent,
            include_finished: args.finished,
        });
        Ok(text_lines_or_empty(
            "(no commands)",
            runs.iter().map(format_command_run),
        ))
    }
}

#[tool_router(router = commands_coord_router, vis = "pub(crate)")]
impl McpHandler {
    /// Cancels a queued command in the caller's project.
    #[tool(description = "Cancel a queued command in this project (coordinator only)")]
    async fn cancel_command(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<CommandRefArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (caller, id, _) =
            ready_visible!(visible_id(self, &ctx, &args.id, require_coord_caller));
        let cancelled = self.app.commands().cancel(
            project_scope(&caller),
            id,
            Killer::Coordinator(caller.agent_id),
        );
        Ok(map_app_result(cancelled, |run| {
            text_ok(format_command_run(&run))
        }))
    }

    /// Moves a queued command to the front of the heavy queue.
    #[tool(
        description = "Move a queued command to the front of the heavy queue (coordinator only)"
    )]
    async fn move_command_to_front(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<CommandRefArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (caller, id, _) =
            ready_visible!(visible_id(self, &ctx, &args.id, require_coord_caller));
        match self
            .app
            .commands()
            .move_to_front(project_scope(&caller), id)
        {
            Ok(()) => Ok(text_ok(format!("moved {id} to front"))),
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Updates per-device admission limits.
    #[tool(
        description = "Set command admission limits (heavy_cap?, min_ram_available_percent?, max_cpu_percent?, act_ram_percent?, memory_policy warn|ask|auto?; coordinator only)"
    )]
    async fn set_command_limits(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<SetCommandLimitsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let _caller = require_coord_caller(&ctx, &self.tokens)?;
        let (_, _, mut limits) = self.app.commands().load();
        if let Some(heavy_cap) = args.heavy_cap {
            limits.heavy_cap = heavy_cap;
        }
        if let Some(min_ram) = args.min_ram_available_percent {
            limits.min_ram_available_percent = min_ram;
        }
        if let Some(max_cpu) = args.max_cpu_percent {
            limits.max_cpu_percent = max_cpu;
        }
        if let Some(act_ram) = args.act_ram_percent {
            limits.act_ram_percent = act_ram;
        }
        if let Some(policy) = args.memory_policy.as_deref() {
            let Some(parsed) = kas_app::MemoryPolicy::parse(policy) else {
                return Ok(app_err(&kas_app::AppError::Validation(format!(
                    "memory_policy must be warn, ask, or auto (got `{policy}`)"
                ))));
            };
            limits.memory_policy = parsed;
        }
        match self.app.commands().set_limits(limits).await {
            Ok(()) => Ok(text_ok(load_text(self).await)),
            Err(err) => Ok(app_err(&err)),
        }
    }
}

async fn load_text(handler: &McpHandler) -> String {
    let (load, running_heavy, limits) = handler.app.commands().load();
    let text = format_system_load(
        &load,
        (running_heavy, handler.app.commands().running_light()),
        &limits,
        queued_len(handler),
        &handler.app.governor().view(),
    );
    let Some(sessions) = handler.app.sessions() else {
        return text;
    };
    match sessions.slots_view().await {
        Ok(slots) => format!(
            "{text}\nAgent sessions: {}/{} live, {} queued, {} asleep",
            slots.live,
            slots.cap,
            slots.queued.len(),
            slots.asleep
        ),
        Err(_) => text,
    }
}

fn queued_len(handler: &McpHandler) -> u32 {
    handler
        .app
        .commands()
        .list(CommandFilter {
            project: None,
            agent: None,
            include_finished: false,
        })
        .into_iter()
        .map(|run| u32::from(matches!(run.status(), CommandStatus::Queued { .. })))
        .sum()
}

fn status_text(handler: &McpHandler, run: &CommandRun) -> String {
    let mut lines = vec![format_command_run(run)];
    if matches!(run.status(), CommandStatus::Queued { .. }) {
        // Queue position/reason already sits in the status line from `format_command_run`.
        return lines.join("\n");
    }
    if let Some(progress) = run.progress() {
        lines.push(format_command_progress(progress));
    }
    if let Some(started) = run.started_at() {
        let end = run
            .finished_at()
            .unwrap_or_else(|| handler.app.deps().clock.now());
        let secs = (end - started).whole_seconds().max(0);
        lines.push(format!("elapsed={secs}s"));
    }
    let mut body = lines.join("\n");
    super::commands_output::append_log_status(handler, run, &mut body);
    body
}
