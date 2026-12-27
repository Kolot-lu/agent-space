//! Derived plan reads: overview, node/phase detail, progress and layout.

use super::forecast::{load_inputs, phase_forecast, product_forecast};
use super::service::{PlanService, PlanSnapshot, missing_node, missing_phase};
use super::views::{
    NodeDetail, NodeView, PhaseDetail, PhaseView, PlanOverview, ProgressReport, TaskBrief,
};
use crate::AppResult;
use kas_domain::{
    Forecast, LayoutOptions, NodeBox, PhaseId, PlanNode, PlanNodeId, PlanNodeKind, Progress,
    ProjectId, RoleName, Task, TaskStatus, layout_tree, rollup_all, rollup_nodes, rollup_phase,
};
use std::collections::{HashMap, HashSet};

impl PlanService {
    /// Depth-limited overview. `depth` `None` returns the whole tree; root is depth 0.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] when the project is missing, [`crate::AppError::Validation`]
    /// when a task links to another project's node.
    pub async fn overview(
        &self,
        project: ProjectId,
        depth: Option<u32>,
    ) -> AppResult<PlanOverview> {
        let snap = self.snapshot(project).await?;
        let views = node_views(&snap);
        let nodes = match depth {
            None => views,
            Some(limit) => views
                .into_iter()
                .filter(|view| node_depth(&snap.nodes, view.node.id()) <= limit)
                .collect(),
        };
        let visible: HashSet<PlanNodeId> = nodes.iter().map(|view| view.node.id()).collect();
        let edges = snap
            .edges
            .iter()
            .filter(|edge| visible.contains(&edge.from) && visible.contains(&edge.to))
            .cloned()
            .collect();
        let (phases, product_forecast) = self.views_with_forecast(project, &snap).await?;
        Ok(PlanOverview {
            nodes,
            edges,
            phases,
            product: product_progress(&snap),
            product_forecast,
        })
    }

    /// Node detail with breadcrumb, children and linked tasks.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] when the node is missing from the project.
    pub async fn node(&self, project: ProjectId, id: PlanNodeId) -> AppResult<NodeDetail> {
        let snap = self.snapshot(project).await?;
        let node = snap
            .nodes
            .iter()
            .find(|node| node.id() == id)
            .cloned()
            .ok_or_else(|| missing_node(id))?;
        let views = node_views(&snap);
        let view = views
            .iter()
            .find(|item| item.node.id() == id)
            .cloned()
            .ok_or_else(|| missing_node(id))?;
        let children = views
            .into_iter()
            .filter(|item| item.node.parent() == Some(id))
            .collect();
        let tasks = snap
            .tasks
            .iter()
            .filter(|task| task.nodes().contains(&id))
            .map(task_brief)
            .collect();
        let edges = snap
            .edges
            .iter()
            .filter(|edge| edge.from == id || edge.to == id)
            .cloned()
            .collect();
        let decisions = node
            .decisions()
            .iter()
            .copied()
            .map(|record| (record, String::new()))
            .collect();
        Ok(NodeDetail {
            view,
            breadcrumb: breadcrumb(&snap.nodes, &node),
            children,
            tasks,
            edges,
            decisions,
        })
    }

    /// Phase detail with its tasks.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] when the phase is missing from the project.
    pub async fn phase(&self, project: ProjectId, id: PhaseId) -> AppResult<PhaseDetail> {
        let snap = self.snapshot(project).await?;
        let phase = snap
            .phases
            .iter()
            .find(|phase| phase.id() == id)
            .cloned()
            .ok_or_else(|| missing_phase(id))?;
        let tasks = snap
            .tasks
            .iter()
            .filter(|task| task.phase_id() == Some(id))
            .cloned()
            .collect();
        let inputs = load_inputs(self, project, &snap).await?;
        Ok(PhaseDetail {
            view: PhaseView {
                progress: rollup_phase(id, &snap.facts),
                forecast: Some(phase_forecast(&snap, &inputs, id)),
                phase,
            },
            tasks,
        })
    }

    /// Product and per-phase progress.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] when the project is missing.
    pub async fn progress(&self, project: ProjectId) -> AppResult<ProgressReport> {
        let snap = self.snapshot(project).await?;
        let (phases, product_forecast) = self.views_with_forecast(project, &snap).await?;
        Ok(ProgressReport {
            product: product_progress(&snap),
            phases,
            product_forecast,
        })
    }

    /// Daemon layout of the current tree.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] when the project is missing.
    pub async fn layout(
        &self,
        project: ProjectId,
        collapsed: &[PlanNodeId],
    ) -> AppResult<Vec<NodeBox>> {
        self.require_project(project).await?;
        let nodes = self.plans.nodes(project).await?;
        Ok(layout_tree(&nodes, collapsed, &LayoutOptions::default()))
    }

    async fn views_with_forecast(
        &self,
        project: ProjectId,
        snap: &PlanSnapshot,
    ) -> AppResult<(Vec<PhaseView>, Option<Forecast>)> {
        let inputs = load_inputs(self, project, snap).await?;
        let phases = snap
            .phases
            .iter()
            .map(|phase| PhaseView {
                progress: rollup_phase(phase.id(), &snap.facts),
                forecast: Some(phase_forecast(snap, &inputs, phase.id())),
                phase: phase.clone(),
            })
            .collect();
        let forecast = if snap.tasks.is_empty() {
            None
        } else {
            Some(product_forecast(snap, &inputs))
        };
        Ok((phases, forecast))
    }
}

fn node_views(snap: &PlanSnapshot) -> Vec<NodeView> {
    let rolled = rollup_nodes(&snap.nodes, &snap.facts);
    snap.nodes
        .iter()
        .map(|node| NodeView {
            progress: rolled
                .get(&node.id())
                .copied()
                .unwrap_or_else(|| rollup_all(&[])),
            roles: open_roles(snap, node.id()),
            node: node.clone(),
        })
        .collect()
}

fn product_progress(snap: &PlanSnapshot) -> Progress {
    snap.nodes
        .iter()
        .find(|node| node.kind() == PlanNodeKind::Product)
        .and_then(|node| {
            rollup_nodes(&snap.nodes, &snap.facts)
                .get(&node.id())
                .copied()
        })
        .unwrap_or_else(|| rollup_all(&snap.facts))
}

fn open_roles(snap: &PlanSnapshot, node: PlanNodeId) -> Vec<RoleName> {
    let subtree = descendant_ids(&snap.nodes, node);
    let mut roles = Vec::new();
    for task in &snap.tasks {
        if matches!(task.status(), TaskStatus::Done | TaskStatus::Cancelled) {
            continue;
        }
        if task.nodes().iter().any(|id| subtree.contains(id)) && !roles.contains(task.role()) {
            roles.push(task.role().clone());
        }
    }
    roles
}

fn descendant_ids(nodes: &[PlanNode], root: PlanNodeId) -> HashSet<PlanNodeId> {
    let mut ids = HashSet::from([root]);
    let mut grew = true;
    while grew {
        grew = false;
        for node in nodes {
            if let Some(parent) = node.parent()
                && ids.contains(&parent)
                && ids.insert(node.id())
            {
                grew = true;
            }
        }
    }
    ids
}

fn node_depth(nodes: &[PlanNode], id: PlanNodeId) -> u32 {
    let by_id: HashMap<PlanNodeId, &PlanNode> =
        nodes.iter().map(|node| (node.id(), node)).collect();
    let mut depth = 0_u32;
    let mut current = by_id.get(&id).and_then(|node| node.parent());
    let mut seen = HashSet::new();
    while let Some(parent) = current {
        if !seen.insert(parent) {
            break;
        }
        depth = depth.saturating_add(1);
        current = by_id.get(&parent).and_then(|node| node.parent());
    }
    depth
}

fn breadcrumb(nodes: &[PlanNode], node: &PlanNode) -> Vec<(PlanNodeId, String)> {
    let by_id: HashMap<PlanNodeId, &PlanNode> =
        nodes.iter().map(|item| (item.id(), item)).collect();
    let mut chain = vec![(node.id(), node.title().to_owned())];
    let mut current = node.parent();
    let mut seen = HashSet::new();
    while let Some(parent) = current {
        if !seen.insert(parent) {
            break;
        }
        let Some(item) = by_id.get(&parent) else {
            break;
        };
        chain.push((item.id(), item.title().to_owned()));
        current = item.parent();
    }
    chain.reverse();
    chain
}

fn task_brief(task: &Task) -> TaskBrief {
    TaskBrief {
        id: task.id(),
        title: task.title().clone(),
        role: task.role().clone(),
        status: task.status().clone(),
    }
}
