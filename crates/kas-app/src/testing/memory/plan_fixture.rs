//! Shared plan node, phase and task builders for memory tests.

use crate::AppResult;
use crate::ports::{IdGen, PlanRepo, TaskRepo};
use kas_domain::{
    NodeInput, Phase, PhaseId, PhaseInput, PlanNode, PlanNodeId, PlanNodeKind, ProjectId, RoleName,
    Task, TaskId, TaskSpec, TaskTitle,
};
use time::OffsetDateTime;

/// Saves a product-root node titled `title` with `description`.
///
/// # Errors
/// Returns domain validation failures or port storage failures.
pub async fn save_plan_node(
    ids: &dyn IdGen,
    plans: &dyn PlanRepo,
    project: ProjectId,
    title: &str,
    description: &str,
) -> AppResult<PlanNode> {
    let node = PlanNode::new(
        PlanNodeId::from_uuid(ids.next_uuid()),
        project,
        NodeInput {
            parent: None,
            kind: PlanNodeKind::Product,
            title: title.into(),
            description: description.into(),
            stack: Vec::new(),
            paths: Vec::new(),
            decisions: Vec::new(),
            repo: None,
            order: None,
        },
        0,
        OffsetDateTime::UNIX_EPOCH,
    )?;
    plans.save_node(&node).await?;
    Ok(node)
}

/// Saves phase 1 named `name` with `goal`.
///
/// # Errors
/// Returns domain validation failures or port storage failures.
pub async fn save_plan_phase(
    ids: &dyn IdGen,
    plans: &dyn PlanRepo,
    project: ProjectId,
    name: &str,
    goal: &str,
) -> AppResult<Phase> {
    let phase = Phase::new(
        PhaseId::from_uuid(ids.next_uuid()),
        project,
        PhaseInput {
            number: Some(1),
            name: name.into(),
            goal: goal.into(),
            exit_criteria: Vec::new(),
        },
        1,
        OffsetDateTime::UNIX_EPOCH,
    )?;
    plans.save_phase(&phase).await?;
    Ok(phase)
}

/// Saves a core-role task titled `title` whose spec description is `spec`.
///
/// # Errors
/// Returns domain validation failures or port storage failures.
pub async fn save_plan_task(
    ids: &dyn IdGen,
    tasks: &dyn TaskRepo,
    project: ProjectId,
    title: &str,
    spec: &str,
) -> AppResult<Task> {
    let task = Task::new(
        TaskId::from_uuid(ids.next_uuid()),
        project,
        TaskTitle::new(title)?,
        TaskSpec {
            description: spec.into(),
            steps: Vec::new(),
            files: Vec::new(),
            acceptance: Vec::new(),
        },
        RoleName::new("core")?,
    );
    tasks.save(&task).await?;
    Ok(task)
}
