//! Worker-only MCP tools.

use super::coordinator::format_my_settings;
use crate::format::{app_err, format_task, map_app_result, text_err, text_lines_or_empty, text_ok};
use crate::handler::McpHandler;
use crate::handler::forge_text::{ForgeNames, format_task_links};
use crate::handler::question_fmt::format_ask_result;
use crate::handler::tool_prelude::*;
use crate::resolve::require_worker_caller;
use crate::tools::args::{AskCoordinatorArgs, CompleteTaskArgs, NoteArgs};
use kas_app::AppError;
use kas_domain::{AgentId, AgentKind, MessageKind, ProjectId, Recipient, Sender, TaskStatus};

#[tool_router(router = worker_router, vis = "pub(crate)")]
impl McpHandler {
    /// Role, model, rule titles and secret names for the calling worker.
    #[tool(description = "Get this worker's role, model, rule titles and secret names")]
    async fn get_my_settings(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_worker_caller(&ctx, &self.tokens)?;
        let Some(changesets) = self.app.changesets() else {
            return Ok(crate::format::text_err("settings are not available"));
        };
        let mine = changesets.my_settings(caller.agent_id).await;
        let project = self.app.projects().get(caller.project_id).await;
        match (mine, project) {
            (Ok(mine), Ok(project)) => Ok(text_ok(format_my_settings(&mine, &project))),
            (Err(err), _) | (_, Err(err)) => Ok(app_err(&err)),
        }
    }

    /// Returns the task assigned to the calling worker, if any.
    #[tool(description = "Get the tasks assigned to the calling worker, with descriptions")]
    async fn get_my_task(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_worker_caller(&ctx, &self.tokens)?;
        match self.app.tasks().list(caller.project_id).await {
            Ok(tasks) => {
                let mine: Vec<_> = tasks
                    .into_iter()
                    .filter(|task| task.assignee() == Some(caller.agent_id))
                    .collect();
                let lines = with_forge_links(self, &caller, &mine).await;
                Ok(text_lines_or_empty("(no assigned task)", lines))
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
        let (caller, coordinator) = match worker_with_coordinator(
            self,
            &ctx,
            "progress noted locally (no coordinator agent to notify)",
        )
        .await?
        {
            Ok(pair) => pair,
            Err(early) => return Ok(early),
        };
        Ok(map_app_result(
            send_to_coordinator(
                &self.app,
                caller.project_id,
                caller.agent_id,
                coordinator,
                MessageKind::Note,
                "progress",
                args.note,
            )
            .await,
            |_| text_ok("progress note sent to coordinator"),
        ))
    }

    /// Completes the worker's assigned task (→ Review) and reports to the coordinator.
    #[tool(description = "Complete the assigned task and report to the coordinator")]
    async fn complete_task(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<CompleteTaskArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_worker_caller(&ctx, &self.tokens)?;
        let Some(reports) = self.app.reports() else {
            return Ok(crate::format::text_err("reports are not available"));
        };
        let learnings = args.learnings.clone();
        let (task, _) = match reports
            .complete_task(
                caller.agent_id,
                kas_app::CompleteArgs {
                    summary: args.summary,
                    files_changed: args.files_changed,
                    learnings: learnings.clone(),
                    blockers: args.blockers,
                },
            )
            .await
        {
            Ok(done) => done,
            Err(kas_app::AppError::NotFound { entity: "task", .. }) => {
                return Ok(text_ok("no assigned task to complete"));
            }
            Err(err) => return Ok(app_err(&err)),
        };
        let mut result = format!("completed {}", format_task(&task));
        if let Some(note) =
            save_learnings(&self.app, caller.project_id, caller.agent_id, &learnings).await
        {
            result.push('\n');
            result.push_str(&note);
        }
        Ok(text_ok(result))
    }

    /// Asks the project coordinator a question.
    #[tool(description = "Ask the coordinator a question")]
    async fn ask_coordinator(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AskCoordinatorArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (caller, _) =
            match worker_with_coordinator(self, &ctx, "no coordinator agent in project").await? {
                Ok(pair) => pair,
                Err(early) => return Ok(early),
            };
        let Some(questions) = self.app.questions() else {
            return Ok(text_err("questions are not available"));
        };
        match questions
            .ask(caller.agent_id, args.question, args.context, args.blocking)
            .await
        {
            Ok(result) => Ok(text_ok(format_ask_result(&self.app, result).await)),
            Err(err) => Ok(app_err(&err)),
        }
    }
}

enum CoordLookup {
    Found(AgentId),
    Missing,
    Failed(CallToolResult),
}

async fn worker_with_coordinator(
    handler: &McpHandler,
    ctx: &RequestContext<RoleServer>,
    missing: &str,
) -> Result<Result<(crate::auth::McpCaller, AgentId), CallToolResult>, McpError> {
    let caller = require_worker_caller(ctx, &handler.tokens)?;
    Ok(
        match lookup_coordinator(&handler.app, caller.project_id).await {
            CoordLookup::Found(id) => Ok((caller, id)),
            CoordLookup::Missing => Err(text_ok(missing)),
            CoordLookup::Failed(err) => Err(err),
        },
    )
}

async fn lookup_coordinator(app: &crate::app::McpApp, project: ProjectId) -> CoordLookup {
    match find_coordinator(app, project).await {
        Ok(Some(id)) => CoordLookup::Found(id),
        Ok(None) => CoordLookup::Missing,
        Err(err) => CoordLookup::Failed(app_err(&err)),
    }
}

async fn send_to_coordinator(
    app: &crate::app::McpApp,
    project: ProjectId,
    from: AgentId,
    coordinator: AgentId,
    kind: MessageKind,
    subject: &str,
    body: String,
) -> Result<Vec<kas_domain::Message>, AppError> {
    app.mailbox()
        .send(
            kas_app::ProjectScope::Project(project),
            project,
            Sender::Agent { id: from },
            Recipient::Agent { id: coordinator },
            kind,
            subject.into(),
            body,
            None,
        )
        .await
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

async fn save_learnings(
    app: &crate::app::McpApp,
    project: ProjectId,
    caller: AgentId,
    learnings: &[String],
) -> Option<String> {
    let mut failed = 0_usize;
    for learning in learnings {
        let body = learning.trim();
        if body.is_empty() {
            continue;
        }
        let title: String = body.chars().take(80).collect();
        if app
            .memory()
            .remember(
                project,
                Sender::Agent { id: caller },
                kas_domain::NewRecord {
                    kind: kas_domain::MemoryKind::Learning,
                    title,
                    body: body.to_owned(),
                    tags: Vec::new(),
                    links: Vec::new(),
                },
            )
            .await
            .is_err()
        {
            failed = failed.saturating_add(1);
        }
    }
    if failed == 0 {
        None
    } else {
        Some(format!("note: {failed} learning(s) not saved"))
    }
}

/// The task line, then the whole description of a task that is not done.
fn described_task(task: &kas_domain::Task) -> String {
    let mut text = format_task(task);
    let description = &task.spec().description;
    if *task.status() != TaskStatus::Done && !description.is_empty() {
        text.push('\n');
        text.push_str(description);
    }
    text
}

/// Each task line followed by the task's pull-request and issue links, when it has any.
async fn with_forge_links(
    handler: &McpHandler,
    caller: &crate::auth::McpCaller,
    tasks: &[kas_domain::Task],
) -> Vec<String> {
    let Some(forge) = handler.app.forge() else {
        return tasks.iter().map(described_task).collect();
    };
    let repos = match handler.app.projects().get(caller.project_id).await {
        Ok(project) => project
            .repos()
            .iter()
            .map(|repo| (repo.id(), repo.name().to_string()))
            .collect(),
        Err(_) => std::collections::HashMap::new(),
    };
    let names = ForgeNames {
        repos,
        open_tasks: std::collections::HashSet::new(),
    };
    let mut lines = Vec::new();
    for task in tasks {
        let mut line = described_task(task);
        if let Ok(links) = forge.task_links(task.id()).await
            && let Some(extra) = format_task_links(&links, &names)
        {
            line.push('\n');
            line.push_str(&extra);
        }
        lines.push(line);
    }
    lines
}
