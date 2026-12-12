//! Worker-only MCP tools.

use crate::format::{app_err, format_task, text_ok};
use crate::handler::McpHandler;
use crate::resolve::{caller_from_ctx, require_worker};
use crate::tools::args::{AskCoordinatorArgs, CompleteTaskArgs, NoteArgs};
use as_app::AppError;
use as_domain::{AgentId, AgentKind, MessageKind, ProjectId, Recipient, Sender};
use rmcp::{
    ErrorData as McpError, RoleServer, handler::server::wrapper::Parameters, model::CallToolResult,
    service::RequestContext, tool, tool_router,
};

#[tool_router(router = worker_router, vis = "pub(crate)")]
impl McpHandler {
    /// Returns the task assigned to the calling worker, if any.
    #[tool(description = "Get the task assigned to the calling worker")]
    async fn get_my_task(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        require_worker(&caller)?;
        match self.app.tasks().list(caller.project_id).await {
            Ok(tasks) => {
                let mine: Vec<_> = tasks
                    .into_iter()
                    .filter(|task| task.assignee() == Some(caller.agent_id))
                    .collect();
                if mine.is_empty() {
                    return Ok(text_ok("(no assigned task)"));
                }
                let lines: Vec<String> = mine.iter().map(format_task).collect();
                Ok(text_ok(lines.join("\n")))
            }
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Persists a progress note as a mailbox Note to the project coordinator.
    #[tool(description = "Report progress (sends a note to the coordinator)")]
    async fn report_progress(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<NoteArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        require_worker(&caller)?;
        let coordinator = match find_coordinator(&self.app, caller.project_id).await {
            Ok(Some(id)) => id,
            Ok(None) => {
                return Ok(text_ok(
                    "progress noted locally (no coordinator agent to notify)",
                ));
            }
            Err(err) => return Ok(app_err(&err)),
        };
        match self
            .app
            .mailbox()
            .send(
                caller.project_id,
                Sender::Agent {
                    id: caller.agent_id,
                },
                Recipient::Agent { id: coordinator },
                MessageKind::Note,
                "progress".into(),
                args.note,
                None,
            )
            .await
        {
            Ok(_) => Ok(text_ok("progress note sent to coordinator")),
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Completes the worker's assigned task (→ Review) and reports to the coordinator.
    #[tool(description = "Complete the assigned task and report to the coordinator")]
    async fn complete_task(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<CompleteTaskArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        require_worker(&caller)?;
        let task_id = match self.app.tasks().list(caller.project_id).await {
            Ok(tasks) => tasks
                .into_iter()
                .find(|task| task.assignee() == Some(caller.agent_id))
                .map(|task| task.id()),
            Err(err) => return Ok(app_err(&err)),
        };
        let Some(task_id) = task_id else {
            return Ok(text_ok("no assigned task to complete"));
        };
        let task = match self
            .app
            .tasks()
            .complete(task_id, args.summary.clone())
            .await
        {
            Ok(task) => task,
            Err(err) => return Ok(app_err(&err)),
        };
        let mut body = args.summary;
        if !args.files_changed.is_empty() {
            body.push_str("\nfiles: ");
            body.push_str(&args.files_changed.join(", "));
        }
        if !args.learnings.is_empty() {
            body.push_str("\nlearnings: ");
            body.push_str(&args.learnings.join("; "));
        }
        if let Some(blockers) = args.blockers {
            body.push_str("\nblockers: ");
            body.push_str(&blockers);
        }
        if let Ok(Some(coordinator)) = find_coordinator(&self.app, caller.project_id).await {
            let _ = self
                .app
                .mailbox()
                .send(
                    caller.project_id,
                    Sender::Agent {
                        id: caller.agent_id,
                    },
                    Recipient::Agent { id: coordinator },
                    MessageKind::Handoff,
                    "task-report".into(),
                    body,
                    None,
                )
                .await;
        }
        Ok(text_ok(format!("completed {}", format_task(&task))))
    }

    /// Asks the project coordinator a question via the mailbox.
    #[tool(description = "Ask the coordinator a question")]
    async fn ask_coordinator(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AskCoordinatorArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        require_worker(&caller)?;
        let coordinator = match find_coordinator(&self.app, caller.project_id).await {
            Ok(Some(id)) => id,
            Ok(None) => return Ok(text_ok("no coordinator agent in project")),
            Err(err) => return Ok(app_err(&err)),
        };
        let mut body = args.question;
        if let Some(context) = args.context {
            body.push_str("\n\ncontext:\n");
            body.push_str(&context);
        }
        match self
            .app
            .mailbox()
            .send(
                caller.project_id,
                Sender::Agent {
                    id: caller.agent_id,
                },
                Recipient::Agent { id: coordinator },
                MessageKind::Question,
                "question".into(),
                body,
                None,
            )
            .await
        {
            Ok(stored) => {
                let id = stored
                    .first()
                    .map_or_else(|| "(unknown)".into(), |message| message.id().to_string());
                if args.blocking {
                    Ok(text_ok(format!(
                        "question sent id={id} (blocking wait not implemented; poll inbox)"
                    )))
                } else {
                    Ok(text_ok(format!("question sent id={id}")))
                }
            }
            Err(err) => Ok(app_err(&err)),
        }
    }
}

async fn find_coordinator(
    app: &crate::app::McpApp,
    project: ProjectId,
) -> Result<Option<AgentId>, AppError> {
    let agents = app.agents().list(project).await?;
    Ok(agents
        .into_iter()
        .find(|agent| agent.kind() == AgentKind::Coordinator)
        .map(|agent| agent.id()))
}
