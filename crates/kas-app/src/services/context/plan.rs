//! Plan nodes and phase goal appended to the Task section of a pack.

use super::ContextService;
use super::text::pack_item;
use crate::AppResult;
use crate::ports::PlanRepo;
use crate::services::memory::snippet;

use kas_domain::{PackItem, PackSource, Phase, PlanNode, PlanNodeId, ProjectId, Task};
use std::collections::HashMap;

impl ContextService {
    /// Plan items for the Task section. Empty when plans are not wired or the task has none.
    pub(super) async fn plan_pack_items(&self, task: &Task) -> AppResult<Vec<PackItem>> {
        let Some(plans) = self.plans.as_deref() else {
            return Ok(Vec::new());
        };
        if task.nodes().is_empty() && task.phase_id().is_none() {
            return Ok(Vec::new());
        }
        collect_plan_items(plans, task).await
    }
}

async fn collect_plan_items(plans: &dyn PlanRepo, task: &Task) -> AppResult<Vec<PackItem>> {
    let project = task.project_id();
    let mut items = Vec::new();
    if !task.nodes().is_empty() {
        items.extend(node_items(plans, task, project).await?);
    }
    if let Some(item) = phase_item(plans, task, project).await? {
        items.push(item);
    }
    Ok(items)
}

async fn node_items(
    plans: &dyn PlanRepo,
    task: &Task,
    project: ProjectId,
) -> AppResult<Vec<PackItem>> {
    let nodes = plans.nodes(project).await?;
    let by_id = own_nodes(&nodes, project);
    let source = PackSource::Task(task.id());
    let mut items = Vec::new();
    for id in task.nodes() {
        if let Some(node) = by_id.get(id) {
            items.push(pack_item(node_text(node), source.clone()));
        }
    }
    Ok(items)
}

fn own_nodes(nodes: &[PlanNode], project: ProjectId) -> HashMap<PlanNodeId, &PlanNode> {
    nodes
        .iter()
        .filter(|node| node.project() == project)
        .map(|node| (node.id(), node))
        .collect()
}

async fn phase_item(
    plans: &dyn PlanRepo,
    task: &Task,
    project: ProjectId,
) -> AppResult<Option<PackItem>> {
    let Some(phase_id) = task.phase_id() else {
        return Ok(None);
    };
    let phases = plans.phases(project).await?;
    Ok(phases
        .iter()
        .find(|phase| phase.id() == phase_id && phase.project() == project)
        .map(|phase| pack_item(phase_text(phase), PackSource::Task(task.id()))))
}

/// Node line: id, title, and a snippet of the description.
fn node_text(node: &PlanNode) -> String {
    labeled_text(&node.id().to_string(), node.title(), node.description())
}

/// Phase line: id, name, and a snippet of the goal.
fn phase_text(phase: &Phase) -> String {
    labeled_text(&phase.id().to_string(), phase.name(), phase.goal())
}

fn labeled_text(id: &str, title: &str, body: &str) -> String {
    if body.is_empty() {
        return format!("{id}: {title}");
    }
    format!("{id}: {title}\n{}", snippet(body))
}
