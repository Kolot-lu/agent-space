//! Behaviour suite for [`PlanRepo`].

use crate::ports::PlanRepo;
use crate::testing::suites::helpers::{assert_not_found, unwrap_ok};
use kas_domain::{
    EdgeKind, NodeInput, Phase, PhaseId, PhaseInput, PlanEdge, PlanNode, PlanNodeId, PlanNodeKind,
    ProjectId,
};
use time::OffsetDateTime;
use uuid::Uuid;

/// Runs the generic [`PlanRepo`] checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails (the port violated the contract).
pub async fn run(repo: &dyn PlanRepo) {
    let project = ProjectId::from_uuid(Uuid::from_u128(31));
    let other = ProjectId::from_uuid(Uuid::from_u128(32));
    let root = node(1, project, None, PlanNodeKind::Product, "Product", 0);
    let area_b = node(3, project, Some(1), PlanNodeKind::Area, "B", 1);
    let area_a = node(2, project, Some(1), PlanNodeKind::Area, "A", 0);
    let foreign = node(4, other, None, PlanNodeKind::Product, "Other", 0);
    let (Some(root), Some(area_b), Some(area_a), Some(foreign)) = (root, area_b, area_a, foreign)
    else {
        return;
    };

    assert!(repo.save_node(&area_b).await.is_ok());
    assert!(repo.save_node(&root).await.is_ok());
    assert!(repo.save_node(&area_a).await.is_ok());
    assert!(repo.save_node(&foreign).await.is_ok());

    let listed = repo.nodes(project).await;
    assert!(listed.is_ok());
    if let Ok(nodes) = listed {
        assert_eq!(nodes.len(), 3);
        assert_eq!(nodes[0].id(), root.id());
        assert_eq!(nodes[1].id(), area_a.id());
        assert_eq!(nodes[2].id(), area_b.id());
    }

    let mut renamed = area_a.clone();
    assert!(
        renamed
            .update(
                sample_input(Some(root.id()), PlanNodeKind::Area, "Alpha"),
                0,
                OffsetDateTime::UNIX_EPOCH,
            )
            .is_ok()
    );
    assert!(repo.save_node(&renamed).await.is_ok());
    let listed = repo.nodes(project).await.ok().unwrap_or_default();
    assert!(listed.iter().any(|node| node.title() == "Alpha"));

    let edge = PlanEdge {
        from: area_a.id(),
        to: area_b.id(),
        kind: EdgeKind::DependsOn,
    };
    assert!(repo.save_edge(project, &edge).await.is_ok());
    assert!(repo.save_edge(project, &edge).await.is_ok());
    let edges = repo.edges(project).await.ok().unwrap_or_default();
    assert_eq!(edges, vec![edge.clone()]);

    assert!(repo.delete_nodes(project, &[area_a.id()]).await.is_ok());
    let nodes = repo.nodes(project).await.ok().unwrap_or_default();
    assert_eq!(nodes.len(), 2);
    assert_eq!(
        repo.edges(project).await.ok().unwrap_or_default(),
        Vec::<PlanEdge>::new()
    );
    assert_eq!(repo.nodes(other).await.ok().unwrap_or_default().len(), 1);

    assert!(repo.delete_edge(project, &edge).await.is_ok());

    let phase_two = phase(12, project, 2, "Second");
    let phase_one = phase(11, project, 1, "First");
    let (Some(phase_two), Some(phase_one)) = (phase_two, phase_one) else {
        return;
    };
    assert!(repo.save_phase(&phase_two).await.is_ok());
    assert!(repo.save_phase(&phase_one).await.is_ok());
    let phases = repo.phases(project).await.ok().unwrap_or_default();
    assert_eq!(phases.len(), 2);
    assert_eq!(phases[0].number(), 1);
    assert_eq!(phases[1].number(), 2);

    assert!(repo.delete_phase(project, phase_one.id()).await.is_ok());
    assert_eq!(repo.phases(project).await.ok().unwrap_or_default().len(), 1);
    assert_not_found(
        &repo
            .delete_phase(project, PhaseId::from_uuid(Uuid::from_u128(99)))
            .await,
        "phase",
    );
}

fn sample_input(parent: Option<PlanNodeId>, kind: PlanNodeKind, title: &str) -> NodeInput {
    NodeInput {
        title: title.into(),
        kind,
        parent,
        order: None,
        repo: None,
        decisions: Vec::new(),
        paths: Vec::new(),
        stack: Vec::new(),
        description: String::new(),
    }
}

fn node(
    n: u128,
    project: ProjectId,
    parent: Option<u128>,
    kind: PlanNodeKind,
    title: &str,
    order: u32,
) -> Option<PlanNode> {
    unwrap_ok(PlanNode::new(
        PlanNodeId::from_uuid(Uuid::from_u128(n)),
        project,
        sample_input(
            parent.map(|id| PlanNodeId::from_uuid(Uuid::from_u128(id))),
            kind,
            title,
        ),
        order,
        OffsetDateTime::UNIX_EPOCH,
    ))
}

fn phase(n: u128, project: ProjectId, number: u32, name: &str) -> Option<Phase> {
    unwrap_ok(Phase::new(
        PhaseId::from_uuid(Uuid::from_u128(n)),
        project,
        PhaseInput {
            number: Some(number),
            name: name.into(),
            goal: String::new(),
            exit_criteria: Vec::new(),
        },
        number,
        OffsetDateTime::UNIX_EPOCH,
    ))
}
