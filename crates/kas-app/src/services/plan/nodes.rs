//! Node upsert, delete, and edge link/unlink.

use super::cycles::would_cycle;
use super::service::{PlanService, clear_task_links, find_node, missing_node};
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{
    EdgeKind, NodeInput, PlanEdge, PlanNode, PlanNodeId, PlanNodeKind, Project, ProjectId,
    check_parent,
};

pub(super) async fn upsert_node(
    service: &PlanService,
    project: ProjectId,
    id: Option<PlanNodeId>,
    input: NodeInput,
) -> AppResult<PlanNode> {
    let project_entity = crate::services::lookup::load_project(&service.deps, project).await?;
    let mut input = input;
    super::paths::resolve_node_paths(&project_entity, &mut input)?;
    require_node_refs(service, &project_entity, &input).await?;
    let mut nodes = service.plans.nodes(project).await?;
    ensure_root_for_upsert(service, project, &project_entity, &mut nodes, id, &input).await?;
    let saved = match id {
        Some(node_id) => update_existing(service, project, node_id, input, &nodes).await?,
        None => create_node(service, project, input, &nodes).await?,
    };
    service.changed(project);
    Ok(saved)
}

async fn ensure_root_for_upsert(
    service: &PlanService,
    project: ProjectId,
    project_entity: &kas_domain::Project,
    nodes: &mut Vec<PlanNode>,
    id: Option<PlanNodeId>,
    input: &NodeInput,
) -> AppResult<()> {
    if nodes
        .iter()
        .any(|node| node.kind() == PlanNodeKind::Product)
    {
        return Ok(());
    }
    if input.kind == PlanNodeKind::Product && id.is_none() {
        return Ok(());
    }
    let root = create_product_root(service, project, project_entity.name().as_str()).await?;
    nodes.push(root);
    Ok(())
}

pub(super) async fn create_product_root(
    service: &PlanService,
    project: ProjectId,
    title: &str,
) -> AppResult<PlanNode> {
    let input = NodeInput {
        order: Some(0),
        repo: None,
        decisions: Vec::new(),
        paths: Vec::new(),
        stack: Vec::new(),
        description: String::new(),
        title: title.to_owned(),
        kind: PlanNodeKind::Product,
        parent: None,
    };
    let id = PlanNodeId::from_uuid(service.deps.ids.next_uuid());
    let node = PlanNode::new(id, project, input, 0, service.deps.clock.now())?;
    service.plans.save_node(&node).await?;
    Ok(node)
}

async fn create_node(
    service: &PlanService,
    project: ProjectId,
    input: NodeInput,
    nodes: &[PlanNode],
) -> AppResult<PlanNode> {
    if input.kind == PlanNodeKind::Product
        && nodes
            .iter()
            .any(|node| node.kind() == PlanNodeKind::Product)
    {
        return Err(AppError::Validation(
            "project already has a product root".into(),
        ));
    }
    validate_placement(nodes, None, &input)?;
    let order = input
        .order
        .unwrap_or_else(|| next_order(nodes, input.parent));
    let id = PlanNodeId::from_uuid(service.deps.ids.next_uuid());
    let node = PlanNode::new(id, project, input, order, service.deps.clock.now())?;
    service.plans.save_node(&node).await?;
    Ok(node)
}

async fn update_existing(
    service: &PlanService,
    project: ProjectId,
    node_id: PlanNodeId,
    input: NodeInput,
    nodes: &[PlanNode],
) -> AppResult<PlanNode> {
    let mut node = find_node(nodes, node_id)?;
    ProjectScope::Project(project)
        .check_ref(&node)
        .map_err(|_| missing_node(node_id))?;
    validate_placement(nodes, Some(node_id), &input)?;
    let order = input.order.unwrap_or_else(|| node.order());
    node.update(input, order, service.deps.clock.now())?;
    service.plans.save_node(&node).await?;
    Ok(node)
}

async fn require_node_refs(
    service: &PlanService,
    project: &Project,
    input: &NodeInput,
) -> AppResult<()> {
    let scope = ProjectScope::Project(project.id());
    if let Some(repo) = input.repo {
        let loaded = project
            .repos()
            .iter()
            .find(|item| item.id() == repo)
            .ok_or(AppError::NotFound {
                entity: "repo",
                id: repo.to_string(),
            })?;
        scope.check_ref(loaded)?;
    }
    for id in &input.decisions {
        let record = crate::services::lookup::not_found(
            "memory record",
            id.to_string(),
            service.records.get(*id).await?,
        )?;
        scope.check_ref(&record)?;
    }
    Ok(())
}

fn validate_placement(
    nodes: &[PlanNode],
    moving: Option<PlanNodeId>,
    input: &NodeInput,
) -> AppResult<()> {
    let parent_kind = match input.parent {
        None => None,
        Some(parent) => Some(find_node(nodes, parent)?.kind()),
    };
    check_parent(input.kind, parent_kind)?;
    if let (Some(id), Some(parent)) = (moving, input.parent) {
        let edges: Vec<(PlanNodeId, PlanNodeId)> = nodes
            .iter()
            .filter_map(|node| node.parent().map(|p| (node.id(), p)))
            .filter(|(child, _)| *child != id)
            .collect();
        if would_cycle(&edges, id, parent) {
            return Err(AppError::Validation("parent cycle".into()));
        }
    }
    Ok(())
}

pub(super) fn next_order(nodes: &[PlanNode], parent: Option<PlanNodeId>) -> u32 {
    nodes
        .iter()
        .filter(|node| node.parent() == parent)
        .map(PlanNode::order)
        .max()
        .map_or(0, |max| max.saturating_add(1))
}

pub(super) async fn delete_node(
    service: &PlanService,
    project: ProjectId,
    id: PlanNodeId,
    cascade: bool,
) -> AppResult<u32> {
    service.require_project(project).await?;
    let nodes = service.plans.nodes(project).await?;
    find_node(&nodes, id)?;
    let children = nodes.iter().any(|node| node.parent() == Some(id));
    if children && !cascade {
        return Err(AppError::Validation(
            "node has children; pass cascade to delete the subtree".into(),
        ));
    }
    let removed = if cascade {
        subtree_ids(&nodes, id)
    } else {
        vec![id]
    };
    service.plans.delete_nodes(project, &removed).await?;
    clear_task_links(service, project, &removed).await?;
    service.changed(project);
    u32::try_from(removed.len()).map_err(|_| AppError::Validation("too many nodes".into()))
}

fn subtree_ids(nodes: &[PlanNode], root: PlanNodeId) -> Vec<PlanNodeId> {
    let mut ids = vec![root];
    let mut index = 0;
    while index < ids.len() {
        let current = ids[index];
        for node in nodes {
            if node.parent() == Some(current) && !ids.contains(&node.id()) {
                ids.push(node.id());
            }
        }
        index = index.saturating_add(1);
    }
    ids
}

async fn require_edge_nodes(
    service: &PlanService,
    project: ProjectId,
    edge: &PlanEdge,
) -> AppResult<()> {
    service.require_project(project).await?;
    let nodes = service.plans.nodes(project).await?;
    find_node(&nodes, edge.from)?;
    find_node(&nodes, edge.to)?;
    Ok(())
}

pub(super) async fn link(
    service: &PlanService,
    project: ProjectId,
    edge: PlanEdge,
) -> AppResult<()> {
    require_edge_nodes(service, project, &edge).await?;
    if edge.from == edge.to {
        return Err(AppError::Validation(
            "edge cannot link a node to itself".into(),
        ));
    }
    if edge.kind == EdgeKind::DependsOn {
        let edges: Vec<(PlanNodeId, PlanNodeId)> = service
            .plans
            .edges(project)
            .await?
            .into_iter()
            .filter(|stored| stored.kind == EdgeKind::DependsOn)
            .map(|stored| (stored.from, stored.to))
            .collect();
        if would_cycle(&edges, edge.from, edge.to) {
            return Err(AppError::Validation("depends-on cycle".into()));
        }
    }
    service.plans.save_edge(project, &edge).await?;
    service.changed(project);
    Ok(())
}

pub(super) async fn unlink(
    service: &PlanService,
    project: ProjectId,
    edge: PlanEdge,
) -> AppResult<()> {
    require_edge_nodes(service, project, &edge).await?;
    service.plans.delete_edge(project, &edge).await?;
    service.changed(project);
    Ok(())
}
