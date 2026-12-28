//! Reading tasks, for both toolsets: the filtered list and one task.

use super::task_ref::{self, MIN_PREFIX};
use crate::format::{
    app_err, format_task_card, format_task_line, short_task_ids, text_err, text_ok,
};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{caller_from_ctx, parse_phase_id, resolve_prefixed_id};
use crate::tools::args::{GetTaskArgs, ListTasksArgs};
use kas_domain::{Agent, AgentId, PhaseId, ProjectId, Task, TaskStatus};
use std::collections::HashSet;
use std::fmt::Write as _;

const PAGE: usize = 30;
const PAGE_MAX: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StatusFilter {
    Open,
    All,
    Todo,
    InProgress,
    Review,
    Done,
    Blocked,
    Cancelled,
}

impl StatusFilter {
    fn parse(raw: Option<&str>) -> Result<Self, String> {
        Ok(match raw.map_or("", str::trim) {
            "" | "open" => Self::Open,
            "all" => Self::All,
            "todo" => Self::Todo,
            "in_progress" => Self::InProgress,
            "review" | "in_review" => Self::Review,
            "done" => Self::Done,
            "blocked" => Self::Blocked,
            "cancelled" => Self::Cancelled,
            other => {
                return Err(format!(
                    "unknown status `{other}`: open, all, todo, in_progress, review, done, blocked or cancelled"
                ));
            }
        })
    }

    fn admits(self, status: &TaskStatus) -> bool {
        match self {
            Self::Open => !matches!(status, TaskStatus::Done | TaskStatus::Cancelled),
            Self::All => true,
            Self::Todo => *status == TaskStatus::Todo,
            Self::InProgress => *status == TaskStatus::InProgress,
            Self::Review => *status == TaskStatus::Review,
            Self::Done => *status == TaskStatus::Done,
            Self::Blocked => matches!(status, TaskStatus::Blocked { .. }),
            Self::Cancelled => *status == TaskStatus::Cancelled,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::All => "all",
            Self::Todo => "todo",
            Self::InProgress => "in_progress",
            Self::Review => "review",
            Self::Done => "done",
            Self::Blocked => "blocked",
            Self::Cancelled => "cancelled",
        }
    }
}

/// Whose tasks to show.
enum Assignee {
    Nobody,
    Among(HashSet<AgentId>),
}

/// The filters of one `list_tasks` call, resolved against the project.
struct Filter {
    status: StatusFilter,
    phase: Option<PhaseId>,
    role: Option<String>,
    assignee: Option<Assignee>,
    text: Option<String>,
    /// The filters as the caller wrote them, for the first line.
    named: String,
}

impl Filter {
    fn admits(&self, task: &Task) -> bool {
        self.status.admits(task.status())
            && self
                .phase
                .is_none_or(|phase| task.phase_id() == Some(phase))
            && self
                .role
                .as_deref()
                .is_none_or(|role| task.role().as_str() == role)
            && match &self.assignee {
                None => true,
                Some(Assignee::Nobody) => task.assignee().is_none(),
                Some(Assignee::Among(ids)) => task.assignee().is_some_and(|id| ids.contains(&id)),
            }
            && self.text.as_deref().is_none_or(|needle| {
                task.title().as_str().to_lowercase().contains(needle)
                    || task.spec().description.to_lowercase().contains(needle)
            })
    }

    fn heading(&self) -> String {
        let mut line = format!("{} tasks{}", self.status.label(), self.named);
        if self.status == StatusFilter::Open {
            line.push_str("; status=all for every task");
        }
        line
    }
}

#[tool_router(router = task_read_router, vis = "pub(crate)")]
impl McpHandler {
    /// Lists tasks of the caller's project, filtered and paged.
    #[tool(
        description = "List tasks: open ones by default, 30 a page. Filters: status (open, all, todo, in_progress, review, done, blocked, cancelled), phase (id or name), role, assignee (name, id or none), text (in title or description). limit up to 100; after=<id> gives the next page. The short ids work in every tool that takes a task."
    )]
    async fn list_tasks(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ListTasksArgs>,
    ) -> Result<CallToolResult, McpError> {
        let project = caller_from_ctx(&ctx, &self.tokens)?.project_id;
        let mut tasks = match self.app.tasks().list(project).await {
            Ok(tasks) => tasks,
            Err(err) => return Ok(app_err(&err)),
        };
        // Ids are UUIDv7, so this is the order of creation and a page stays where it was.
        tasks.sort_by_key(|task| task.id().to_string());
        let agents = match self.app.agents().list_with_removed(project).await {
            Ok(agents) => agents,
            Err(err) => return Ok(app_err(&err)),
        };
        let filter = match self.task_filter(project, &args, &agents).await {
            Ok(filter) => filter,
            Err(message) => return Ok(text_err(message)),
        };
        let after = match args.after.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(raw) => match task_ref::match_task(raw, &tasks) {
                Ok(id) => Some(id.to_string()),
                Err(message) => return Ok(text_err(message)),
            },
        };
        let limit = args
            .limit
            .map_or(PAGE, |limit| usize::try_from(limit).unwrap_or(PAGE_MAX))
            .clamp(1, PAGE_MAX);
        Ok(text_ok(task_page(
            &tasks,
            &agents,
            &filter,
            after.as_deref(),
            limit,
        )))
    }

    /// Reads one task of the caller's project.
    #[tool(
        description = "Read one task of the project: title, status, role, assignee, phase, links, decisions and description. Any task, not only your own; no messages or diffs."
    )]
    async fn get_task(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<GetTaskArgs>,
    ) -> Result<CallToolResult, McpError> {
        let project = caller_from_ctx(&ctx, &self.tokens)?.project_id;
        let tasks = match self.app.tasks().list(project).await {
            Ok(tasks) => tasks,
            Err(err) => return Ok(app_err(&err)),
        };
        let id = match task_ref::match_task(&args.task, &tasks) {
            Ok(id) => id,
            Err(message) => return Ok(text_err(message)),
        };
        // Only this project's tasks are in the list, so another project's id is not found.
        let Some(task) = tasks.iter().find(|task| task.id() == id) else {
            return Ok(text_err(format!("task `{id}` not found")));
        };
        let assignee = match task.assignee() {
            Some(agent) => match self.app.agents().list_with_removed(project).await {
                Ok(agents) => agent_name(&agents, agent),
                Err(err) => return Ok(app_err(&err)),
            },
            None => None,
        };
        let phase = match self.phase_name(project, task.phase_id()).await {
            Ok(phase) => phase,
            Err(message) => return Ok(text_err(message)),
        };
        Ok(text_ok(format_task_card(
            task,
            assignee.as_deref(),
            phase.as_deref(),
            &tasks,
        )))
    }
}

impl McpHandler {
    /// Id and name of every phase of the project.
    async fn phases(&self, project: ProjectId) -> Result<Vec<(PhaseId, String)>, String> {
        let Some(plan) = self.app.plan() else {
            return Ok(Vec::new());
        };
        let overview = plan
            .overview(project, Some(0))
            .await
            .map_err(|err| err.to_string())?;
        Ok(overview
            .phases
            .iter()
            .map(|view| (view.phase.id(), view.phase.name().to_owned()))
            .collect())
    }

    async fn phase_name(
        &self,
        project: ProjectId,
        phase: Option<PhaseId>,
    ) -> Result<Option<String>, String> {
        let Some(phase) = phase else {
            return Ok(None);
        };
        Ok(self
            .phases(project)
            .await?
            .into_iter()
            .find(|(id, _)| *id == phase)
            .map(|(_, name)| name))
    }

    async fn task_filter(
        &self,
        project: ProjectId,
        args: &ListTasksArgs,
        agents: &[Agent],
    ) -> Result<Filter, String> {
        let given = |raw: &Option<String>| {
            raw.as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
        };
        let (phase, role, assignee, text) = (
            given(&args.phase),
            given(&args.role),
            given(&args.assignee),
            given(&args.text),
        );
        let mut named = String::new();
        for (name, value) in [
            ("phase", &phase),
            ("role", &role),
            ("assignee", &assignee),
            ("text", &text),
        ] {
            if let Some(value) = value {
                let _ = write!(named, ", {name}={value}");
            }
        }
        let phase = match phase {
            Some(raw) => Some(self.phase_named(project, &raw).await?),
            None => None,
        };
        let assignee = assignee.map(|raw| agents_named(agents, &raw)).transpose()?;
        Ok(Filter {
            status: StatusFilter::parse(args.status.as_deref())?,
            phase,
            role,
            assignee,
            text: text.map(|text| text.to_lowercase()),
            named,
        })
    }

    async fn phase_named(&self, project: ProjectId, raw: &str) -> Result<PhaseId, String> {
        let phases = self.phases(project).await?;
        if let Some((id, _)) = phases
            .iter()
            .find(|(_, name)| name.to_lowercase() == raw.to_lowercase())
        {
            return Ok(*id);
        }
        let ids: Vec<PhaseId> = phases.iter().map(|(id, _)| *id).collect();
        resolve_prefixed_id(raw, parse_phase_id, &ids, "phase")
            .map_err(|_| format!("no phase `{raw}`"))
    }
}

/// Everyone `raw` names: an agent name can have been used again after a removal.
fn agents_named(agents: &[Agent], raw: &str) -> Result<Assignee, String> {
    if raw == "none" || raw == "-" {
        return Ok(Assignee::Nobody);
    }
    let needle = raw.to_ascii_lowercase();
    let ids: HashSet<AgentId> = agents
        .iter()
        .filter(|agent| {
            agent.name().as_str().eq_ignore_ascii_case(raw)
                || (needle.len() >= MIN_PREFIX && agent.id().to_string().starts_with(&needle))
        })
        .map(Agent::id)
        .collect();
    if ids.is_empty() {
        return Err(format!("no agent `{raw}`; list_agents shows the names"));
    }
    Ok(Assignee::Among(ids))
}

fn agent_name(agents: &[Agent], id: AgentId) -> Option<String> {
    agents
        .iter()
        .find(|agent| agent.id() == id)
        .map(|agent| agent.name().as_str().to_owned())
}

fn task_page(
    tasks: &[Task],
    agents: &[Agent],
    filter: &Filter,
    after: Option<&str>,
    limit: usize,
) -> String {
    let short = short_task_ids(tasks, MIN_PREFIX);
    let id_of = |task: &Task| {
        short
            .get(&task.id())
            .cloned()
            .unwrap_or_else(|| task.id().to_string())
    };
    let mut rest = tasks
        .iter()
        .filter(|task| after.is_none_or(|after| task.id().to_string().as_str() > after))
        .filter(|task| filter.admits(task));
    let page: Vec<&Task> = rest.by_ref().take(limit).collect();
    let more = rest.count();
    let mut text = filter.heading();
    for task in &page {
        let assignee = task
            .assignee()
            .map(|id| agent_name(agents, id).unwrap_or_else(|| id.to_string()));
        let _ = write!(
            text,
            "\n{}",
            format_task_line(task, &id_of(task), assignee.as_deref())
        );
    }
    match page.last() {
        None => text.push_str("\n(no tasks)"),
        Some(last) if more > 0 => {
            let _ = write!(text, "\n{more} more, after={}", id_of(last));
        }
        Some(_) => {}
    }
    text
}
