//! [`PlanService`]: plan graph mutations, derived reads and task-status events.

use super::listen::SeenTask;
use super::throttle::PlanThrottle;
use crate::ports::{MemoryRepo, PlanRepo};
use crate::services::lookup::{load_project, not_found, save_task};
use crate::services::{Delay, TokioDelay};
use crate::{AppError, AppResult, Deps};
use kas_domain::{
    Estimate, NodeInput, Phase, PhaseId, PhaseInput, PlanEdge, PlanNode, PlanNodeId, ProjectId,
    Task, TaskFacts, TaskId,
};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// Hours used when a task has no estimate (size M).
pub(crate) const UNSET_ESTIMATE_HOURS: f64 = 6.0;

/// Application service for the built-in plan of a project.
pub struct PlanService {
    pub(super) deps: Deps,
    pub(super) plans: Arc<dyn PlanRepo>,
    pub(super) records: Arc<dyn MemoryRepo>,
    pub(super) throttle: Arc<PlanThrottle>,
    pub(super) seen: Arc<Mutex<HashMap<kas_domain::TaskId, SeenTask>>>,
}

impl PlanService {
    /// Builds a service over shared deps and the plan repository.
    #[must_use]
    pub fn new(deps: Deps, plans: Arc<dyn PlanRepo>, records: Arc<dyn MemoryRepo>) -> Self {
        Self::with_delay(deps, plans, records, Arc::new(TokioDelay))
    }

    /// Same as [`Self::new`], with an injectable [`Delay`] for the trailing `PlanChanged`.
    #[must_use]
    pub fn with_delay(
        deps: Deps,
        plans: Arc<dyn PlanRepo>,
        records: Arc<dyn MemoryRepo>,
        delay: Arc<dyn Delay>,
    ) -> Self {
        let throttle = Arc::new(PlanThrottle::new(
            Arc::clone(&deps.clock),
            Arc::clone(&deps.bus),
            delay,
        ));
        let service = Self {
            deps,
            plans,
            records,
            throttle,
            seen: Arc::new(Mutex::new(HashMap::new())),
        };
        service.spawn_task_listener();
        service
    }

    /// Creates or updates a plan node. Creates the product root lazily on the first upsert.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for an unknown project or node, [`AppError::Validation`] on a
    /// parent cycle or a second product root, [`AppError::Domain`] on invalid fields.
    pub async fn upsert_node(
        &self,
        project: ProjectId,
        id: Option<PlanNodeId>,
        input: NodeInput,
    ) -> AppResult<PlanNode> {
        super::nodes::upsert_node(self, project, id, input).await
    }

    /// Deletes a node. Children require `cascade`; deleted links are cleared on tasks.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the node is missing, [`AppError::Validation`] when the node
    /// has children and `cascade` is false.
    pub async fn delete_node(
        &self,
        project: ProjectId,
        id: PlanNodeId,
        cascade: bool,
    ) -> AppResult<u32> {
        super::nodes::delete_node(self, project, id, cascade).await
    }

    /// Stores an edge. A `DependsOn` cycle is refused.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for unknown nodes, [`AppError::Validation`] on a cycle.
    pub async fn link(&self, project: ProjectId, edge: PlanEdge) -> AppResult<()> {
        super::nodes::link(self, project, edge).await
    }

    /// Removes an edge when present.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when either node is missing from the project.
    pub async fn unlink(&self, project: ProjectId, edge: PlanEdge) -> AppResult<()> {
        super::nodes::unlink(self, project, edge).await
    }

    /// Creates or updates a phase. Inserting at number `N` shifts `N..` by one.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for an unknown project or phase, [`AppError::Domain`] on invalid
    /// fields.
    pub async fn upsert_phase(
        &self,
        project: ProjectId,
        id: Option<PhaseId>,
        input: PhaseInput,
    ) -> AppResult<Phase> {
        super::phases::upsert_phase(self, project, id, input).await
    }

    /// Deletes a phase. Tasks require `reassign_to`.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the phase is missing, [`AppError::Validation`] when the phase
    /// still has tasks and `reassign_to` is omitted.
    pub async fn delete_phase(
        &self,
        project: ProjectId,
        id: PhaseId,
        reassign_to: Option<PhaseId>,
    ) -> AppResult<()> {
        super::phases::delete_phase(self, project, id, reassign_to).await
    }

    /// Replaces a task's phase, linked nodes and estimate.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the task, phase or a node is missing or belongs to another
    /// project, [`AppError::Domain`] when the node list is too long.
    pub async fn set_task_plan(
        &self,
        project: ProjectId,
        task: TaskId,
        input: super::TaskPlanInput,
    ) -> AppResult<Task> {
        super::task_plan::set_task_plan(self, project, task, input).await
    }

    pub(super) async fn require_project(&self, project: ProjectId) -> AppResult<()> {
        load_project(&self.deps, project).await.map(|_| ())
    }

    pub(super) fn changed(&self, project: ProjectId) {
        self.throttle.notify(project);
    }

    pub(super) async fn snapshot(&self, project: ProjectId) -> AppResult<PlanSnapshot> {
        self.require_project(project).await?;
        let nodes = self.plans.nodes(project).await?;
        let edges = self.plans.edges(project).await?;
        let phases = self.plans.phases(project).await?;
        let tasks = self.deps.tasks.list_by_project(project).await?;
        validate_task_links(self, project, &nodes, &tasks).await?;
        let facts = tasks.iter().map(task_facts).collect();
        Ok(PlanSnapshot {
            nodes,
            edges,
            phases,
            tasks,
            facts,
        })
    }

    fn spawn_task_listener(&self) {
        super::listen::spawn(self);
    }
}

pub(super) struct PlanSnapshot {
    pub(super) nodes: Vec<PlanNode>,
    pub(super) edges: Vec<PlanEdge>,
    pub(super) phases: Vec<Phase>,
    pub(super) tasks: Vec<Task>,
    pub(super) facts: Vec<TaskFacts>,
}

async fn validate_task_links(
    service: &PlanService,
    project: ProjectId,
    nodes: &[PlanNode],
    tasks: &[Task],
) -> AppResult<()> {
    let own: HashSet<PlanNodeId> = nodes.iter().map(PlanNode::id).collect();
    let foreign: Vec<PlanNodeId> = tasks
        .iter()
        .flat_map(|task| task.nodes().iter().copied())
        .filter(|id| !own.contains(id))
        .collect();
    if foreign.is_empty() {
        return Ok(());
    }
    for other in service.deps.projects.list().await? {
        if other.id() == project {
            continue;
        }
        let ids: HashSet<PlanNodeId> = service
            .plans
            .nodes(other.id())
            .await?
            .into_iter()
            .map(|node| node.id())
            .collect();
        if foreign.iter().any(|id| ids.contains(id)) {
            return Err(AppError::Validation(
                "task links to a node of another project".into(),
            ));
        }
    }
    Ok(())
}

pub(super) fn task_facts(task: &Task) -> TaskFacts {
    TaskFacts {
        id: task.id(),
        status: task.status().clone(),
        estimate_hours: task
            .estimate()
            .as_ref()
            .map_or(UNSET_ESTIMATE_HOURS, Estimate::hours),
        nodes: task.nodes().to_vec(),
        phase: task.phase_id(),
    }
}

pub(super) fn missing_node(id: PlanNodeId) -> AppError {
    AppError::NotFound {
        entity: "plan_node",
        id: id.to_string(),
    }
}

pub(super) fn missing_phase(id: PhaseId) -> AppError {
    AppError::NotFound {
        entity: "phase",
        id: id.to_string(),
    }
}

pub(super) fn find_node(nodes: &[PlanNode], id: PlanNodeId) -> AppResult<PlanNode> {
    not_found(
        "plan_node",
        id.to_string(),
        nodes.iter().find(|node| node.id() == id).cloned(),
    )
}

pub(super) async fn clear_task_links(
    service: &PlanService,
    project: ProjectId,
    removed: &[PlanNodeId],
) -> AppResult<()> {
    let gone: HashSet<PlanNodeId> = removed.iter().copied().collect();
    for mut task in service.deps.tasks.list_by_project(project).await? {
        if task.nodes().iter().any(|id| gone.contains(id)) {
            let kept: Vec<PlanNodeId> = task
                .nodes()
                .iter()
                .copied()
                .filter(|id| !gone.contains(id))
                .collect();
            task.set_nodes(kept)?;
            save_task(&service.deps, task).await?;
        }
    }
    Ok(())
}
