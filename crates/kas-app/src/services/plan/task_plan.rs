//! Replace a task's phase, node links and estimate as one plan mutation.

use super::service::{PlanService, find_node, missing_phase};
use super::views::TaskPlanInput;
use crate::services::lookup::{not_found, save_task};
use crate::{AppError, AppResult};
use kas_domain::{PhaseId, ProjectId, Task, TaskId};

pub(super) async fn set_task_plan(
    service: &PlanService,
    project: ProjectId,
    task_id: TaskId,
    input: TaskPlanInput,
) -> AppResult<Task> {
    service.require_project(project).await?;
    let mut task = load_project_task(service, project, task_id).await?;
    require_phase(service, project, input.phase).await?;
    require_nodes(service, project, &input.nodes).await?;
    task.set_phase(input.phase);
    task.set_nodes(input.nodes)?;
    task.set_estimate(input.estimate);
    let saved = save_task(&service.deps, task).await?;
    service.changed(project);
    Ok(saved)
}

async fn load_project_task(
    service: &PlanService,
    project: ProjectId,
    task_id: TaskId,
) -> AppResult<Task> {
    let task = not_found(
        "task",
        task_id.to_string(),
        service.deps.tasks.get(task_id).await?,
    )?;
    if task.project_id() != project {
        return Err(AppError::NotFound {
            entity: "task",
            id: task_id.to_string(),
        });
    }
    Ok(task)
}

async fn require_phase(
    service: &PlanService,
    project: ProjectId,
    phase: Option<PhaseId>,
) -> AppResult<()> {
    let Some(id) = phase else {
        return Ok(());
    };
    let phases = service.plans.phases(project).await?;
    if phases.iter().any(|item| item.id() == id) {
        Ok(())
    } else {
        Err(missing_phase(id))
    }
}

async fn require_nodes(
    service: &PlanService,
    project: ProjectId,
    nodes: &[kas_domain::PlanNodeId],
) -> AppResult<()> {
    if nodes.is_empty() {
        return Ok(());
    }
    let stored = service.plans.nodes(project).await?;
    for id in nodes {
        find_node(&stored, *id)?;
    }
    Ok(())
}
