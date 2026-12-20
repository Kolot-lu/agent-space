//! In-memory [`PlanRepo`].

use super::table::{Table, not_found};
use crate::AppResult;
use crate::ports::PlanRepo;
use crate::testing::util::lock;
use kas_domain::{Phase, PhaseId, PlanEdge, PlanNode, PlanNodeId, ProjectId};
use std::collections::HashMap;
use std::sync::Mutex;

/// In-memory [`PlanRepo`].
#[derive(Default)]
pub struct FakePlanRepo {
    nodes: Mutex<Table<PlanNodeId, PlanNode>>,
    edges: Mutex<HashMap<ProjectId, Vec<PlanEdge>>>,
    phases: Mutex<Table<PhaseId, Phase>>,
}

impl FakePlanRepo {
    /// Empty plan store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl PlanRepo for FakePlanRepo {
    async fn save_node(&self, node: &PlanNode) -> AppResult<()> {
        lock(&self.nodes).upsert(node.id(), node.clone());
        Ok(())
    }

    async fn delete_nodes(&self, project: ProjectId, ids: &[PlanNodeId]) -> AppResult<()> {
        let mut nodes = lock(&self.nodes);
        for id in ids {
            if nodes.get(id).is_some_and(|node| node.project() == project) {
                nodes.remove(id);
            }
        }
        drop(nodes);
        let mut edges = lock(&self.edges);
        if let Some(list) = edges.get_mut(&project) {
            list.retain(|edge| !ids.contains(&edge.from) && !ids.contains(&edge.to));
        }
        Ok(())
    }

    async fn nodes(&self, project: ProjectId) -> AppResult<Vec<PlanNode>> {
        let table = lock(&self.nodes);
        let mut nodes: Vec<PlanNode> = table
            .values()
            .filter(|node| node.project() == project)
            .cloned()
            .collect();
        nodes.sort_by(|left, right| {
            left.parent()
                .cmp(&right.parent())
                .then_with(|| left.order().cmp(&right.order()))
                .then_with(|| left.id().cmp(&right.id()))
        });
        Ok(nodes)
    }

    async fn save_edge(&self, project: ProjectId, edge: &PlanEdge) -> AppResult<()> {
        let mut edges = lock(&self.edges);
        let list = edges.entry(project).or_default();
        if !list.contains(edge) {
            list.push(edge.clone());
        }
        Ok(())
    }

    async fn delete_edge(&self, project: ProjectId, edge: &PlanEdge) -> AppResult<()> {
        let mut edges = lock(&self.edges);
        if let Some(list) = edges.get_mut(&project) {
            list.retain(|stored| stored != edge);
        }
        Ok(())
    }

    async fn edges(&self, project: ProjectId) -> AppResult<Vec<PlanEdge>> {
        let edges = lock(&self.edges);
        let mut list = edges.get(&project).cloned().unwrap_or_default();
        list.sort_by(|left, right| {
            left.from
                .cmp(&right.from)
                .then_with(|| left.to.cmp(&right.to))
                .then_with(|| edge_kind_ord(left.kind).cmp(&edge_kind_ord(right.kind)))
        });
        Ok(list)
    }

    async fn save_phase(&self, phase: &Phase) -> AppResult<()> {
        lock(&self.phases).upsert(phase.id(), phase.clone());
        Ok(())
    }

    async fn delete_phase(&self, project: ProjectId, id: PhaseId) -> AppResult<()> {
        let mut phases = lock(&self.phases);
        match phases.get(&id) {
            Some(phase) if phase.project() == project => {
                phases.remove(&id);
                Ok(())
            }
            _ => Err(not_found("phase", &id)),
        }
    }

    async fn phases(&self, project: ProjectId) -> AppResult<Vec<Phase>> {
        let table = lock(&self.phases);
        let mut phases: Vec<Phase> = table
            .values()
            .filter(|phase| phase.project() == project)
            .cloned()
            .collect();
        phases.sort_by(|left, right| {
            left.number()
                .cmp(&right.number())
                .then_with(|| left.id().cmp(&right.id()))
        });
        Ok(phases)
    }
}

fn edge_kind_ord(kind: kas_domain::EdgeKind) -> u8 {
    match kind {
        kas_domain::EdgeKind::DependsOn => 0,
        kas_domain::EdgeKind::Uses => 1,
    }
}
