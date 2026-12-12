//! Coordinator-only MCP tools.

use crate::format::{app_err, bad_args, format_agent, format_permission, format_task, text_ok};
use crate::handler::McpHandler;
use crate::resolve::{
    caller_from_ctx, parse_agent_id, parse_agent_kind, parse_agent_name, parse_model,
    parse_permission_mode, parse_role_name, parse_task_command, parse_task_id, parse_task_title,
    require_coordinator,
};
use crate::tools::args::{
    AgentRefArgs, AnswerPermissionArgs, AssignTaskArgs, CreateTaskArgs, SendInputArgs,
    SpawnAgentArgs, UpdateTaskArgs,
};
use as_domain::{AgentKind, Answerer, ModelChoice, TaskSpec};
use rmcp::{
    ErrorData as McpError, RoleServer, handler::server::wrapper::Parameters, model::CallToolResult,
    service::RequestContext, tool, tool_router,
};
use std::str::FromStr;

#[tool_router(router = coordinator_router, vis = "pub(crate)")]
impl McpHandler {
    /// Spawns an agent in the caller's project.
    #[tool(
        description = "Spawn an agent (name, role, provider?, model?, permissions?). Omit model to use settings defaults."
    )]
    async fn spawn_agent(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<SpawnAgentArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        require_coordinator(&caller)?;
        let name = parse_agent_name(&args.name)?;
        let role = parse_role_name(&args.role)?;
        let permission_mode = parse_permission_mode(args.permissions.as_deref())?;
        let kind = parse_agent_kind(args.kind.as_deref())?;
        let model = resolve_spawn_model(&self.app, caller.project_id, &role, kind, &args)?;
        match self
            .app
            .agents()
            .spawn(caller.project_id, name, role, kind, model, permission_mode)
            .await
        {
            Ok(agent) => {
                self.app
                    .settings()
                    .record_last_used(caller.project_id, agent.model().clone());
                Ok(text_ok(format!("spawned {}", format_agent(&agent))))
            }
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Sends prompt text to a live agent session.
    #[tool(description = "Send input text to an agent")]
    async fn send_input(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<SendInputArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        require_coordinator(&caller)?;
        let id = parse_agent_id(&args.agent)?;
        match self.app.agents().send_input(id, args.text).await {
            Ok(()) => Ok(text_ok(format!("input sent to {id}"))),
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Pauses an agent.
    #[tool(description = "Pause an agent")]
    async fn pause_agent(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AgentRefArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        require_coordinator(&caller)?;
        let id = parse_agent_id(&args.agent)?;
        match self.app.agents().pause(id).await {
            Ok(agent) => Ok(text_ok(format!("paused {}", format_agent(&agent)))),
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Resumes a paused agent.
    #[tool(description = "Resume a paused agent")]
    async fn resume_agent(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AgentRefArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        require_coordinator(&caller)?;
        let id = parse_agent_id(&args.agent)?;
        match self.app.agents().resume(id).await {
            Ok(agent) => Ok(text_ok(format!("resumed {}", format_agent(&agent)))),
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Stops an agent.
    #[tool(description = "Stop an agent")]
    async fn stop_agent(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AgentRefArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        require_coordinator(&caller)?;
        let id = parse_agent_id(&args.agent)?;
        match self.app.agents().stop(id).await {
            Ok(agent) => Ok(text_ok(format!("stopped {}", format_agent(&agent)))),
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Creates a task in the project.
    #[tool(description = "Create a task (title, role, description?)")]
    async fn create_task(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<CreateTaskArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        require_coordinator(&caller)?;
        let title = parse_task_title(&args.title)?;
        let role = parse_role_name(&args.role)?;
        let spec = TaskSpec {
            description: args.description.unwrap_or_default(),
            ..TaskSpec::default()
        };
        match self
            .app
            .tasks()
            .create(caller.project_id, title, spec, role)
            .await
        {
            Ok(task) => Ok(text_ok(format!("created {}", format_task(&task)))),
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Applies a workflow command to a task.
    #[tool(description = "Update a task with a workflow command")]
    async fn update_task(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<UpdateTaskArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        require_coordinator(&caller)?;
        let id = parse_task_id(&args.task)?;
        let command = parse_task_command(&args.command)?;
        match self.app.tasks().apply(id, command).await {
            Ok(task) => Ok(text_ok(format!("updated {}", format_task(&task)))),
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Assigns or clears a task assignee.
    #[tool(description = "Assign a task to an agent (or clear assignee)")]
    async fn assign_task(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AssignTaskArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        require_coordinator(&caller)?;
        let id = parse_task_id(&args.task)?;
        let assignee = match args
            .agent
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(raw) => Some(parse_agent_id(raw)?),
            None => None,
        };
        match self.app.tasks().assign(id, assignee).await {
            Ok(task) => Ok(text_ok(format!("assigned {}", format_task(&task)))),
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Lists pending permission requests for agents in the project.
    #[tool(description = "List pending permission requests in the project")]
    async fn list_permission_requests(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        require_coordinator(&caller)?;
        let agents = match self.app.agents().list(caller.project_id).await {
            Ok(agents) => agents,
            Err(err) => return Ok(app_err(&err)),
        };
        let ids: Vec<_> = agents.iter().map(as_domain::Agent::id).collect();
        match self.app.deps().permissions.list_pending(&ids).await {
            Ok(requests) => {
                if requests.is_empty() {
                    return Ok(text_ok("(no pending permissions)"));
                }
                let lines: Vec<String> = requests.iter().map(format_permission).collect();
                Ok(text_ok(lines.join("\n")))
            }
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Answers a pending permission request.
    #[tool(description = "Answer a permission request (id, choice)")]
    async fn answer_permission(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AnswerPermissionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        require_coordinator(&caller)?;
        let id = as_domain::PermissionRequestId::from_str(args.id.trim()).map_err(|_| {
            McpError::invalid_params(format!("invalid permission id: {}", args.id), None)
        })?;
        match self
            .app
            .agents()
            .answer_permission(id, args.choice, Answerer::Coordinator)
            .await
        {
            Ok(request) => Ok(text_ok(format!("answered {}", format_permission(&request)))),
            Err(err) => Ok(app_err(&err)),
        }
    }
}

fn resolve_spawn_model(
    app: &crate::app::McpApp,
    project: as_domain::ProjectId,
    role: &as_domain::RoleName,
    kind: AgentKind,
    args: &SpawnAgentArgs,
) -> Result<ModelChoice, McpError> {
    if let Some(model) = args.model.as_deref() {
        let provider = args
            .provider
            .as_deref()
            .ok_or_else(|| bad_args("provider is required when model is set"))?;
        parse_model(provider, model)
    } else {
        let for_coordinator = matches!(kind, AgentKind::Coordinator);
        Ok(app.settings().resolve(for_coordinator, project, role, None))
    }
}
