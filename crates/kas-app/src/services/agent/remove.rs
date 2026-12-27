//! Removing an agent from its project. The record stays, so history keeps its name, and no
//! checkout is ever deleted here.

use super::AgentService;
use crate::ports::UnsavedWork;
use crate::services::{CommandFilter, CommandService};
use crate::{AppError, AppEvent, AppResult, ProjectScope};
use kas_domain::{
    Agent, AgentId, AgentKind, CommandRun, CommandStatus, DomainError, Killer, RepoCheckout,
    RepoId, ResumeStatus, Task, TaskStatus,
};
use std::path::PathBuf;
use std::sync::Arc;

/// A checkout of the agent that holds work found nowhere else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsavedCheckout {
    /// Repository of the checkout.
    pub repo: RepoId,
    /// Checkout folder.
    pub path: PathBuf,
    /// What it holds.
    pub work: UnsavedWork,
    /// Why it could not be read; it then counts as holding work.
    pub problem: Option<String>,
}

/// Answer of [`AgentService::remove`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentRemoval {
    /// False when the caller has to confirm first; nothing was changed then.
    pub removed: bool,
    /// Checkouts with work of their own. They stay on disk.
    pub unsaved: Vec<UnsavedCheckout>,
    /// Commands of the agent that were running; removal kills them.
    pub running: Vec<CommandRun>,
}

impl AgentService {
    /// Binds the command service, whose commands of a removed agent are ended.
    pub fn bind_commands(&self, commands: &Arc<CommandService>) {
        *super::lock(&self.commands) = Some(Arc::downgrade(commands));
    }

    /// Removes an agent that is not working from its project.
    ///
    /// Refused while a task of the agent waits for approval, with or without `confirm`: without
    /// an assignee, approving it would merge nothing.
    ///
    /// With uncommitted files, commits missing from the default branch or running commands it
    /// only lists them, unless `confirm` is set. Queued commands are cancelled either way, open
    /// permission requests close and unfinished tasks lose their assignee.
    ///
    /// # Errors
    /// [`AppError::NotFound`], [`AppError::Validation`] for a working or already removed agent or one with a task in
    /// review,
    /// [`AppError::Domain`] for the coordinator, or storage and runtime failures.
    pub async fn remove(
        &self,
        scope: ProjectScope,
        id: AgentId,
        confirm: bool,
    ) -> AppResult<AgentRemoval> {
        let gate = self.liveness.session_lock(id);
        // Holds off a wake between the checks and the removal.
        let held = gate.lock().await;
        let agent = self.load_scoped_agent(scope, id).await?;
        let mut removed = agent.clone();
        removed
            .remove(self.deps.clock.now())
            .map_err(|err| refused(&agent, err))?;
        self.refuse_with_work_in_review(&agent).await?;
        let unsaved = self.unsaved_checkouts(&agent).await?;
        let commands = self.commands_of(&agent);
        let running: Vec<CommandRun> = commands
            .iter()
            .filter(|run| matches!(run.status(), CommandStatus::Running { .. }))
            .cloned()
            .collect();
        let needs_confirm = !unsaved.is_empty() || !running.is_empty();
        if needs_confirm && !confirm {
            return Ok(AgentRemoval {
                removed: false,
                unsaved,
                running,
            });
        }
        self.dequeue(id);
        if let Some(session) = self.take_session(id)
            && let Err(err) = session.close().await
        {
            tracing::warn!(agent_id = %id, %err, "closing the removed agent's session failed");
        }
        self.deps.mcp.revoke(id)?;
        self.close_permissions(id).await?;
        self.unassign_open_tasks(&agent).await?;
        self.deps.agents.save(&removed).await?;
        drop(held);
        self.clear_spawn_warning(id);
        self.deps.bus.publish(AppEvent::AgentDeleted { id });
        // Only now: their notices are refused by a removed agent instead of waking it.
        self.end_commands(&commands).await;
        if let Some(storage) = self.storage() {
            storage.schedule_scan(agent.project_id());
        }
        self.publish_slots();
        self.pump_queue().await;
        Ok(AgentRemoval {
            removed: true,
            unsaved,
            running,
        })
    }

    async fn unsaved_checkouts(&self, agent: &Agent) -> AppResult<Vec<UnsavedCheckout>> {
        let Some(workspace) = agent.workspace() else {
            return Ok(Vec::new());
        };
        let project = self.load_project(agent.project_id()).await?;
        let mut found = Vec::new();
        for checkout in workspace.checkouts() {
            // A repository that left the project has no known default branch.
            let branch = project
                .repos()
                .iter()
                .find(|repo| repo.id() == checkout.repo)
                .map_or("", |repo| repo.default_branch());
            found.extend(self.inspect(&checkout, Some(branch)).await);
        }
        for snapshot in workspace.read_only_checkouts() {
            found.extend(self.inspect(snapshot, None).await);
        }
        Ok(found)
    }

    async fn inspect(
        &self,
        checkout: &RepoCheckout,
        default_branch: Option<&str>,
    ) -> Option<UnsavedCheckout> {
        let checked = self
            .deps
            .workspace
            .unsaved_work(&checkout.path, default_branch)
            .await;
        let (work, problem) = match checked {
            Ok(work) if work.is_empty() => return None,
            Ok(work) => (work, None),
            Err(err) => (UnsavedWork::default(), Some(err.to_string())),
        };
        Some(UnsavedCheckout {
            repo: checkout.repo,
            path: checkout.path.clone(),
            work,
            problem,
        })
    }

    fn command_service(&self) -> Option<Arc<CommandService>> {
        super::lock(&self.commands)
            .as_ref()
            .and_then(std::sync::Weak::upgrade)
    }

    fn commands_of(&self, agent: &Agent) -> Vec<CommandRun> {
        self.command_service().map_or_default(|commands| {
            commands.list(CommandFilter {
                project: Some(agent.project_id()),
                agent: Some(agent.id()),
                include_finished: false,
            })
        })
    }

    async fn end_commands(&self, runs: &[CommandRun]) {
        let Some(commands) = self.command_service() else {
            return;
        };
        for run in runs {
            let scope = ProjectScope::Project(run.project());
            // A queued one may have started since it was listed.
            if commands.cancel(scope, run.id(), Killer::User).is_ok() {
                continue;
            }
            let reason = "the agent was removed".to_owned();
            if let Err(err) = commands.kill(scope, run.id(), Killer::User, reason).await {
                tracing::warn!(command = %run.id(), %err, "ending a removed agent's command failed");
            }
        }
    }

    async fn close_permissions(&self, id: AgentId) -> AppResult<()> {
        for mut request in self.deps.permissions.list_pending(&[id]).await? {
            request.cancel()?;
            self.deps.permissions.save(&request).await?;
            self.deps.bus.publish(AppEvent::PermissionSaved { request });
        }
        Ok(())
    }

    async fn refuse_with_work_in_review(&self, agent: &Agent) -> AppResult<()> {
        let tasks = self.deps.tasks.list_by_project(agent.project_id()).await?;
        let waiting: Vec<String> = tasks
            .iter()
            .filter(|task| task.assignee() == Some(agent.id()) && awaits_approval(task))
            .map(|task| format!("\"{}\" ({})", task.title().as_str(), task.id()))
            .collect();
        if waiting.is_empty() {
            return Ok(());
        }
        Err(AppError::Validation(format!(
            "agent `{}` has work waiting for approval: {}; approve it or send it back first",
            agent.name().as_str(),
            waiting.join(", ")
        )))
    }

    async fn unassign_open_tasks(&self, agent: &Agent) -> AppResult<()> {
        let tasks = self.deps.tasks.list_by_project(agent.project_id()).await?;
        for mut task in tasks {
            let open = !matches!(task.status(), TaskStatus::Done) && !awaits_approval(&task);
            if task.assignee() == Some(agent.id()) && open {
                task.assign(None);
                crate::services::lookup::save_task(&self.deps, task).await?;
            }
        }
        Ok(())
    }
}

/// In review (which covers the merge queue), or blocked and going back there.
fn awaits_approval(task: &Task) -> bool {
    matches!(
        task.status(),
        TaskStatus::Review
            | TaskStatus::Blocked {
                resume_to: ResumeStatus::Review
            }
    )
}

/// Says what to do when the agent is working; other refusals are the domain's own words.
fn refused(agent: &Agent, err: DomainError) -> AppError {
    if agent.kind() == AgentKind::Coordinator {
        return err.into();
    }
    AppError::Validation(format!(
        "agent `{}` is {}; stop it first",
        agent.name().as_str(),
        agent.status().name()
    ))
}
