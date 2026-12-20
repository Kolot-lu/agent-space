//! Sample plan [`kas_protocol::Command`] values for the parity table.

use kas_protocol::{Command, ProjectId as WireProjectId, TaskId};

pub(super) fn plan_commands(project: &WireProjectId) -> Vec<Command> {
    vec![
        Command::GetPlanOverview {
            project_id: project.clone(),
            depth: Some(2),
        },
        Command::GetPlanNode {
            project_id: project.clone(),
            node_id: kas_protocol::PlanNodeId::new("00000000-0000-0000-0000-000000000011"),
        },
        Command::GetPlanPhase {
            project_id: project.clone(),
            phase_id: kas_protocol::PhaseId::new("00000000-0000-0000-0000-000000000012"),
        },
        Command::GetPlanProgress {
            project_id: project.clone(),
        },
        Command::GetPlanLayout {
            project_id: project.clone(),
            collapsed: Vec::new(),
        },
        Command::UpsertPlanNode {
            project_id: project.clone(),
            node_id: None,
            input: sample_node_input(),
        },
        Command::DeletePlanNode {
            project_id: project.clone(),
            node_id: kas_protocol::PlanNodeId::new("00000000-0000-0000-0000-000000000011"),
            cascade: false,
        },
        Command::LinkPlanNodes {
            project_id: project.clone(),
            edge: sample_edge(),
        },
        Command::UnlinkPlanNodes {
            project_id: project.clone(),
            edge: sample_edge(),
        },
        Command::UpsertPlanPhase {
            project_id: project.clone(),
            phase_id: None,
            input: kas_protocol::PlanPhaseInput {
                number: Some(1),
                name: "P1".into(),
                goal: String::new(),
                exit_criteria: Vec::new(),
            },
        },
        Command::DeletePlanPhase {
            project_id: project.clone(),
            phase_id: kas_protocol::PhaseId::new("00000000-0000-0000-0000-000000000012"),
            reassign_to: None,
        },
        Command::SetTaskPlan {
            project_id: project.clone(),
            task_id: TaskId::new("00000000-0000-0000-0000-000000000010"),
            phase_id: None,
            node_ids: Vec::new(),
            estimate: Some(kas_protocol::Estimate::Size(kas_protocol::TaskSize::M)),
        },
    ]
}

fn sample_node_input() -> kas_protocol::PlanNodeInput {
    kas_protocol::PlanNodeInput {
        parent: Some(kas_protocol::PlanNodeId::new(
            "00000000-0000-0000-0000-000000000011",
        )),
        kind: kas_protocol::PlanNodeKind::Area,
        title: "Billing".into(),
        description: "parity sample area".into(),
        stack: vec!["sqlite".into(), "axum".into()],
        paths: Vec::new(),
        decisions: Vec::new(),
        repo: None,
        order: Some(3),
    }
}

fn sample_edge() -> kas_protocol::PlanEdge {
    kas_protocol::PlanEdge {
        from: kas_protocol::PlanNodeId::new("00000000-0000-0000-0000-000000000011"),
        to: kas_protocol::PlanNodeId::new("00000000-0000-0000-0000-000000000013"),
        kind: kas_protocol::EdgeKind::DependsOn,
    }
}
