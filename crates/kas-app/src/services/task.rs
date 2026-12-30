//! Task create/assign/apply/complete use cases.

use super::AgentService;
use super::checkpoint::{
    LABEL_BEFORE_START, LABEL_SENT_BACK, LABEL_SUBMITTED, maybe_auto_checkpoint,
};
use crate::ports::CompletionGate;
use crate::{AppError, AppResult, Deps, ProjectScope};
use kas_domain::{
    AgentId, ProjectId, RoleName, Task, TaskCommand, TaskId, TaskSpec, TaskStatus, TaskTitle,
};
use std::sync::{Arc, Mutex, Weak};

/// Creates and advances tasks within a project.
#[derive(Clone)]
pub struct TaskService {
    deps: Deps,
    gate: Option<Arc<dyn CompletionGate>>,
    agents: Arc<Mutex<Option<Arc<AgentService>>>>,
    reviewer: Arc<Mutex<Option<Weak<crate::ReviewerService>>>>,
}

impl TaskService {
    /// Builds a service over the shared dependency bundle.
    #[must_use]
    pub fn new(deps: Deps) -> Self {
        Self {
            deps,
            gate: None,
            agents: Arc::new(Mutex::new(None)),
            reviewer: Arc::new(Mutex::new(None)),
        }
    }

    /// Runs `gate` at the start of [`Self::complete`].
    #[must_use]
    pub fn with_gate(mut self, gate: Arc<dyn CompletionGate>) -> Self {
        self.gate = Some(gate);
        self
    }

    /// Binds the agent service that recopies skills when a task starts.
    pub fn bind_agents(&self, agents: Arc<AgentService>) {
        *crate::services::lock(&self.agents) = Some(agents);
    }

    /// Binds the optional reviewer so leaving Review cancels an open record.
    pub fn bind_reviewer(&self, reviewer: Arc<crate::ReviewerService>) {
        *crate::services::lock(&self.reviewer) = Some(Arc::downgrade(&reviewer));
        // Only a weak edge is kept: the reviewer owns the services that call back into it.
        drop(reviewer);
    }

    /// Creates a todo task after ensuring the project exists.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the project is missing, or storage failures.
    pub async fn create(
        &self,
        project: ProjectId,
        title: TaskTitle,
        spec: TaskSpec,
        role: RoleName,
    ) -> AppResult<Task> {
        self.require_project(project).await?;
        let id = TaskId::from_uuid(self.deps.ids.next_uuid());
        let task = Task::new(id, project, title, spec, role);
        self.save_task(task).await
    }

    /// Loads a task by id.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when missing, or storage failures.
    pub async fn get(&self, scope: ProjectScope, id: TaskId) -> AppResult<Task> {
        scope.check(self.load_task(id).await?)
    }

    /// Lists tasks of a project ordered by id.
    ///
    /// # Errors
    /// Returns storage failures from the task repository.
    pub async fn list(&self, project: ProjectId) -> AppResult<Vec<Task>> {
        self.deps.tasks.list_by_project(project).await
    }

    /// Sets or clears the assignee and persists the task.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the task or assignee is missing, or storage failures.
    pub async fn assign(
        &self,
        scope: ProjectScope,
        id: TaskId,
        assignee: Option<AgentId>,
    ) -> AppResult<Task> {
        let mut task = self.get(scope, id).await?;
        if let Some(agent_id) = assignee {
            refuse_cancelled(&task)?;
            self.require_assignee(scope, &task, agent_id).await?;
        }
        task.assign(assignee);
        let task = self.save_task(task).await?;
        self.refresh_started_skills(&task).await;
        Ok(task)
    }

    async fn require_assignee(
        &self,
        scope: ProjectScope,
        task: &Task,
        agent_id: AgentId,
    ) -> AppResult<()> {
        let agent = self
            .deps
            .agents
            .get(agent_id)
            .await?
            .ok_or_else(|| AppError::NotFound {
                entity: "agent",
                id: agent_id.to_string(),
            })?;
        ProjectScope::Project(task.project_id()).check_ref(&agent)?;
        scope.check_ref(&agent)?;
        if agent.is_removed() {
            return Err(AppError::Validation(format!(
                "agent `{}` was removed",
                agent.name().as_str()
            )));
        }
        Ok(())
    }

    /// Applies a workflow command via [`Task::apply_at`] with the service clock.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`], [`AppError::Domain`] on invalid transitions, or storage
    /// failures.
    pub async fn apply(
        &self,
        scope: ProjectScope,
        id: TaskId,
        command: TaskCommand,
    ) -> AppResult<Task> {
        if matches!(command, TaskCommand::Cancel | TaskCommand::Reopen) {
            return Err(AppError::Validation(
                "cancel and reopen have their own calls".into(),
            ));
        }
        let mut task = self.get(scope, id).await?;
        refuse_cancelled(&task)?;
        let was_review = matches!(task.status(), TaskStatus::Review);
        task.apply_at(command, self.deps.clock.now())?;
        if command == TaskCommand::SubmitForReview {
            crate::services::hand_in::record(&self.deps, &mut task).await?;
        }
        let task = self.save_task(task).await?;
        let reviewer = crate::services::lock(&self.reviewer)
            .as_ref()
            .and_then(Weak::upgrade);
        if was_review
            && !matches!(task.status(), TaskStatus::Review)
            && let Some(reviewer) = reviewer
            && let Err(err) = reviewer.cancel_open_for_task(task.id()).await
        {
            tracing::warn!(%err, "reviewer cancel after leaving Review failed");
        }
        match command {
            TaskCommand::Start => {
                maybe_auto_checkpoint(&self.deps, &task, LABEL_BEFORE_START).await;
                self.refresh_started_skills(&task).await;
            }
            TaskCommand::SubmitForReview => {
                maybe_auto_checkpoint(&self.deps, &task, LABEL_SUBMITTED).await;
            }
            TaskCommand::RequestChanges => {
                maybe_auto_checkpoint(&self.deps, &task, LABEL_SENT_BACK).await;
            }
            _ => {}
        }
        Ok(task)
    }

    /// Starts the todo task `agent` is working on, once: the one [`kas_domain::current_task`]
    /// picks. Does nothing when the agent has no task, the task is already started or
    /// further along, or several tasks could be meant (then the agent must name one).
    /// Returns the task when it moved.
    ///
    /// # Errors
    /// Storage failures, or a task that cannot start.
    pub async fn start_current(
        &self,
        project: ProjectId,
        agent: AgentId,
    ) -> AppResult<Option<Task>> {
        let tasks = self.deps.tasks.list_by_project(project).await?;
        if !kas_domain::ambiguous_tasks(&tasks, agent).is_empty() {
            return Ok(None);
        }
        let Some(task) = kas_domain::current_task(&tasks, agent) else {
            return Ok(None);
        };
        if *task.status() != TaskStatus::Todo || task.cancellation().is_some() {
            return Ok(None);
        }
        let id = task.id();
        self.apply(ProjectScope::Project(project), id, TaskCommand::Start)
            .await
            .map(Some)
    }

    /// Sets the summary and drives the task toward [`TaskStatus::Review`].
    ///
    /// From `Todo`: `Start` then `SubmitForReview`. From `InProgress`: `SubmitForReview`.
    /// From `Review`: leave status and only update the summary. Other statuses yield
    /// [`AppError::Domain`] from an invalid transition.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`], [`AppError::Domain`], or storage failures.
    pub async fn complete(
        &self,
        scope: ProjectScope,
        id: TaskId,
        summary: String,
    ) -> AppResult<Task> {
        Ok(self.complete_noting(scope, id, summary).await?.0)
    }

    /// [`Self::complete`] that also says when the earlier hand-in point was kept.
    pub(crate) async fn complete_noting(
        &self,
        scope: ProjectScope,
        id: TaskId,
        summary: String,
    ) -> AppResult<(Task, Option<String>)> {
        let mut task = self.get(scope, id).await?;
        refuse_cancelled(&task)?;
        self.reject_if_gated(&task).await?;
        task.set_summary(Some(summary));
        let status = task.status().clone();
        let now = self.deps.clock.now();
        let mut auto_labels: Vec<&'static str> = Vec::new();
        match status {
            TaskStatus::Review => {}
            TaskStatus::Todo => {
                task.apply_at(TaskCommand::Start, now)?;
                task.apply_at(TaskCommand::SubmitForReview, now)?;
                // Same disk state as after Start; only the review label is meaningful.
                auto_labels.push(LABEL_SUBMITTED);
            }
            // InProgress → Review; Done/Blocked → InvalidTransition via apply_at.
            TaskStatus::InProgress
            | TaskStatus::Done
            | TaskStatus::Cancelled
            | TaskStatus::Blocked { .. } => {
                task.apply_at(TaskCommand::SubmitForReview, now)?;
                auto_labels.push(LABEL_SUBMITTED);
            }
        }
        // Handing in again from Review moves the point, unless the agent has moved on: then
        // its worktree holds the next task's work.
        let next = if auto_labels.is_empty() {
            self.assignee_next_task(&task).await?
        } else {
            None
        };
        let mut kept = None;
        match next {
            Some(next) if !task.hand_ins().is_empty() => kept = Some(kept_note(&task, &next)),
            Some(_) => {}
            None => crate::services::hand_in::record(&self.deps, &mut task).await?,
        }
        let task = self.save_task(task).await?;
        for label in auto_labels {
            maybe_auto_checkpoint(&self.deps, &task, label).await;
        }
        Ok((task, kept))
    }

    async fn assignee_next_task(&self, task: &Task) -> AppResult<Option<Task>> {
        let tasks = self.deps.tasks.list_by_project(task.project_id()).await?;
        Ok(tasks.into_iter().find(|other| {
            other.id() != task.id()
                && other.assignee() == task.assignee()
                && matches!(other.status(), TaskStatus::InProgress)
        }))
    }

    async fn refresh_started_skills(&self, task: &Task) {
        if !matches!(task.status(), TaskStatus::InProgress) {
            return;
        }
        let Some(assignee) = task.assignee() else {
            return;
        };
        let Some(agents) = crate::services::lock(&self.agents).clone() else {
            return;
        };
        agents.refresh_launch_skills(assignee).await;
    }

    async fn reject_if_gated(&self, task: &Task) -> AppResult<()> {
        let Some(gate) = self.gate.as_ref() else {
            return Ok(());
        };
        let failures = gate.check(task).await?;
        if failures.is_empty() {
            return Ok(());
        }
        let lines = failures
            .iter()
            .map(|failure| {
                format!(
                    "rule \"{}\" ({}): {}",
                    failure.title, failure.check, failure.detail
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        Err(AppError::Validation(lines))
    }

    async fn require_project(&self, id: ProjectId) -> AppResult<()> {
        if self.deps.projects.get(id).await?.is_none() {
            return Err(AppError::NotFound {
                entity: "project",
                id: id.to_string(),
            });
        }
        Ok(())
    }

    async fn load_task(&self, id: TaskId) -> AppResult<Task> {
        self.deps
            .tasks
            .get(id)
            .await?
            .ok_or_else(|| AppError::NotFound {
                entity: "task",
                id: id.to_string(),
            })
    }

    async fn save_task(&self, task: Task) -> AppResult<Task> {
        crate::services::lookup::save_task(&self.deps, task).await
    }
}

/// Moves a todo task to in progress with the effects of [`TaskService::apply`] that do not
/// need the agent service: save, board event and the checkpoint before the start. For callers
/// that already hold the agent service and refresh the launch skills themselves.
pub(crate) async fn start_todo(deps: &Deps, mut task: Task) -> AppResult<Task> {
    refuse_cancelled(&task)?;
    task.apply_at(TaskCommand::Start, deps.clock.now())?;
    let task = crate::services::lookup::save_task(deps, task).await?;
    maybe_auto_checkpoint(deps, &task, LABEL_BEFORE_START).await;
    Ok(task)
}

/// Nothing more happens to a cancelled task until it is reopened.
pub(crate) fn refuse_cancelled(task: &Task) -> AppResult<()> {
    let Some(cancellation) = task.cancellation() else {
        return Ok(());
    };
    let reason = cancellation
        .reason
        .as_ref()
        .map_or_else(String::new, |reason| format!(" ({reason})"));
    Err(AppError::Validation(format!(
        "task \"{}\" was cancelled{reason}; it is not worked on or merged. Stop, unless the \
         coordinator reopens it",
        task.title().as_str()
    )))
}

fn kept_note(task: &Task, next: &Task) -> String {
    let commits: Vec<String> = task
        .hand_ins()
        .iter()
        .map(|point| point.commit.chars().take(7).collect())
        .collect();
    format!(
        "The handed-in commit {} is kept, because \"{}\" is in progress.",
        commits.join(", "),
        next.title().as_str()
    )
}
