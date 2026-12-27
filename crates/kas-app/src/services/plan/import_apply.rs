//! Applies and undoes a parsed plan import: phases, nodes and tasks in one go.

use super::nodes::{create_product_root, next_order};
use super::service::PlanService;
use crate::services::lookup::{load_project, save_task};
use crate::{AppError, AppResult};
use kas_domain::{
    ImportStatus, NodeInput, ParsedPlan, Phase, PhaseId, PhaseInput, PlanNode, PlanNodeId,
    PlanNodeKind, PlanPath, Project, ProjectId, Reconciliation, RoleName, SourceRef, Task, TaskId,
    TaskSpec, TaskStatus, TaskTitle, check_parent, task_spec_text, worst_verdict,
};
use std::collections::HashMap;

/// What one import created, for undo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportedIds {
    /// Nodes created.
    pub nodes: Vec<PlanNodeId>,
    /// Phases created.
    pub phases: Vec<PhaseId>,
    /// Tasks created.
    pub tasks: Vec<TaskId>,
}

fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

fn import_role(project: &Project) -> AppResult<RoleName> {
    let found = project
        .repos()
        .iter()
        .find_map(|repo| repo.roles().first().cloned());
    match found {
        Some(role) => Ok(role),
        None => Ok(RoleName::new("core")?),
    }
}

fn task_status(status: ImportStatus) -> TaskStatus {
    match status {
        ImportStatus::Todo => TaskStatus::Todo,
        ImportStatus::InProgress => TaskStatus::InProgress,
        ImportStatus::Done => TaskStatus::Done,
    }
}

impl PlanService {
    /// Creates what `plan` describes that does not exist yet and returns the created ids.
    ///
    /// Items already imported from the same file with the same title are skipped, so a re-import
    /// never duplicates and never overwrites a status the user changed. `verdicts` (one per
    /// task, or empty) set the reconciliation of the nodes the tasks belong to.
    ///
    /// A failure part-way removes what this call had created before returning the error.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for an unknown project, [`AppError::Domain`] for invalid fields,
    /// storage failures.
    pub async fn apply_import(
        &self,
        project: ProjectId,
        plan: &ParsedPlan,
        verdicts: &[Reconciliation],
    ) -> AppResult<ImportedIds> {
        let mut created = ImportedIds::default();
        match self.apply_into(project, plan, verdicts, &mut created).await {
            Ok(()) => {
                self.changed(project);
                Ok(created)
            }
            Err(err) => {
                let _ = self.undo_import(project, &created).await;
                Err(err)
            }
        }
    }

    async fn apply_into(
        &self,
        project: ProjectId,
        plan: &ParsedPlan,
        verdicts: &[Reconciliation],
        created: &mut ImportedIds,
    ) -> AppResult<()> {
        let entity = load_project(&self.deps, project).await?;
        let mut nodes = self.plans.nodes(project).await?;
        if !nodes.iter().any(|n| n.kind() == PlanNodeKind::Product) {
            nodes.push(create_product_root(self, project, entity.name().as_str()).await?);
        }
        let root = nodes
            .iter()
            .find(|n| n.kind() == PlanNodeKind::Product)
            .map(PlanNode::id)
            .ok_or_else(|| AppError::Validation("project has no product root".into()))?;
        let phases = self.import_phases(project, plan, created).await?;
        let node_ids = self
            .import_nodes(&entity, plan, &mut nodes, root, created)
            .await?;
        let role = import_role(&entity)?;
        self.import_tasks(project, plan, (&phases, &node_ids, &role), created)
            .await?;
        self.set_import_verdicts(plan, verdicts, &node_ids, &mut nodes)
            .await
    }

    async fn import_phases(
        &self,
        project: ProjectId,
        plan: &ParsedPlan,
        created: &mut ImportedIds,
    ) -> AppResult<HashMap<u32, PhaseId>> {
        let existing = self.plans.phases(project).await?;
        let mut map: HashMap<u32, PhaseId> =
            existing.iter().map(|p| (p.number(), p.id())).collect();
        for phase in &plan.phases {
            if map.contains_key(&phase.number) {
                continue;
            }
            let id = PhaseId::from_uuid(self.deps.ids.next_uuid());
            let input = PhaseInput {
                number: Some(phase.number),
                name: phase.name.clone(),
                goal: String::new(),
                exit_criteria: Vec::new(),
            };
            let saved = Phase::new(id, project, input, phase.number, self.deps.clock.now())?;
            self.plans.save_phase(&saved).await?;
            created.phases.push(id);
            map.insert(phase.number, id);
        }
        Ok(map)
    }

    async fn import_nodes(
        &self,
        entity: &Project,
        plan: &ParsedPlan,
        nodes: &mut Vec<PlanNode>,
        root: PlanNodeId,
        created: &mut ImportedIds,
    ) -> AppResult<Vec<PlanNodeId>> {
        let mut ids: Vec<PlanNodeId> = Vec::with_capacity(plan.nodes.len());
        for item in &plan.nodes {
            let parent = item
                .parent
                .and_then(|p| ids.get(p).copied())
                .unwrap_or(root);
            let found = nodes.iter().find(|n| {
                n.source().is_some_and(|s| s.file == item.source.file)
                    && n.parent() == Some(parent)
                    && same(n.title(), &item.title)
            });
            if let Some(node) = found {
                ids.push(node.id());
                continue;
            }
            let parent_kind = nodes.iter().find(|n| n.id() == parent).map(PlanNode::kind);
            let kind = if check_parent(item.kind, parent_kind).is_ok() {
                item.kind
            } else {
                PlanNodeKind::Feature
            };
            let mut input = NodeInput {
                parent: Some(parent),
                kind,
                title: item.title.clone(),
                description: item.description.clone(),
                stack: Vec::new(),
                paths: item
                    .paths
                    .iter()
                    .map(|p| PlanPath {
                        repo: None,
                        path: p.clone(),
                    })
                    .collect(),
                decisions: Vec::new(),
                repo: None,
                order: Some(next_order(nodes, Some(parent))),
            };
            if super::paths::resolve_node_paths(entity, &mut input).is_err() {
                input.paths.clear();
            }
            let id = PlanNodeId::from_uuid(self.deps.ids.next_uuid());
            let order = input.order.unwrap_or(0);
            let mut node = PlanNode::new(id, entity.id(), input, order, self.deps.clock.now())?;
            node.set_source(Some(item.source.clone()));
            self.plans.save_node(&node).await?;
            created.nodes.push(id);
            ids.push(id);
            nodes.push(node);
        }
        Ok(ids)
    }

    async fn import_tasks(
        &self,
        project: ProjectId,
        plan: &ParsedPlan,
        (phases, node_ids, role): (&HashMap<u32, PhaseId>, &[PlanNodeId], &RoleName),
        created: &mut ImportedIds,
    ) -> AppResult<()> {
        let existing = self.deps.tasks.list_by_project(project).await?;
        for item in &plan.tasks {
            let dup = existing.iter().any(|t| {
                t.import_source()
                    .is_some_and(|s| s.file == item.source.file)
                    && same(t.title().as_str(), &item.title)
            });
            let Ok(title) = TaskTitle::new(item.title.clone()) else {
                continue;
            };
            if dup {
                continue;
            }
            let spec = TaskSpec {
                description: task_spec_text(item),
                ..TaskSpec::default()
            };
            let id = TaskId::from_uuid(self.deps.ids.next_uuid());
            let source = SourceRef {
                file: item.source.file.clone(),
                line: item.source.line,
            };
            let mut task = Task::imported(
                id,
                project,
                title,
                spec,
                role.clone(),
                (source, task_status(item.status)),
            );
            task.set_phase(item.phase.and_then(|n| phases.get(&n).copied()));
            if let Some(node) = item.node.and_then(|n| node_ids.get(n)) {
                task.set_nodes(vec![*node])?;
            }
            save_task(&self.deps, task).await?;
            created.tasks.push(id);
        }
        Ok(())
    }

    async fn set_import_verdicts(
        &self,
        plan: &ParsedPlan,
        verdicts: &[Reconciliation],
        node_ids: &[PlanNodeId],
        nodes: &mut [PlanNode],
    ) -> AppResult<()> {
        if verdicts.len() != plan.tasks.len() {
            return Ok(());
        }
        for (idx, id) in node_ids.iter().enumerate() {
            let own = plan
                .tasks
                .iter()
                .zip(verdicts)
                .filter(|(t, _)| t.node == Some(idx))
                .map(|(_, v)| *v);
            let Some(verdict) = worst_verdict(own) else {
                continue;
            };
            if let Some(node) = nodes.iter_mut().find(|n| n.id() == *id) {
                node.set_reconciliation(Some(verdict), false, self.deps.clock.now());
                self.plans.save_node(node).await?;
            }
        }
        Ok(())
    }

    /// Deletes exactly what an import created: tasks that are still imported, then nodes and
    /// phases. Tasks of the user are never touched.
    ///
    /// # Errors
    /// Storage failures.
    pub async fn undo_import(&self, project: ProjectId, ids: &ImportedIds) -> AppResult<()> {
        for id in &ids.tasks {
            if let Some(task) = self.deps.tasks.get(*id).await?
                && task.project_id() == project
                && task.import_source().is_some()
            {
                crate::services::hand_in::release(&self.deps, &task).await;
                self.deps.tasks.delete(*id).await?;
            }
        }
        if !ids.nodes.is_empty() {
            super::service::clear_task_links(self, project, &ids.nodes).await?;
            self.plans.delete_nodes(project, &ids.nodes).await?;
        }
        for id in &ids.phases {
            self.plans.delete_phase(project, *id).await?;
        }
        self.changed(project);
        Ok(())
    }
}

impl PlanService {
    /// Sets or clears the reconciliation verdict of a node.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the node is missing, or storage failures.
    pub async fn set_reconciliation(
        &self,
        project: ProjectId,
        node: PlanNodeId,
        value: Option<Reconciliation>,
        accepted: bool,
    ) -> AppResult<()> {
        let nodes = self.plans.nodes(project).await?;
        let mut found = super::service::find_node(&nodes, node)?;
        found.set_reconciliation(value, accepted, self.deps.clock.now());
        self.plans.save_node(&found).await?;
        self.changed(project);
        Ok(())
    }
}
