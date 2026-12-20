//! Plan read and write UI commands.

use super::{Handler, done, failure};
use crate::mapping;
use kas_protocol::{
    CommandOutput, Estimate, Outcome, PhaseId, PlanEdge, PlanNodeId, PlanNodeInput, PlanPhaseInput,
    ProjectId, TaskId,
};

impl Handler {
    pub(super) async fn get_plan_overview(
        &self,
        project_id: ProjectId,
        depth: Option<u32>,
    ) -> Outcome {
        self.with_project_id(project_id, |id| async move {
            match self.plan.overview(id, depth).await {
                Ok(view) => Outcome::Success {
                    output: CommandOutput::PlanOverview {
                        overview: mapping::plan_overview(&view),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn get_plan_node(
        &self,
        project_id: ProjectId,
        node_id: PlanNodeId,
    ) -> Outcome {
        self.with_node(project_id, node_id, |project, id| async move {
            match self.plan.node(project, id).await {
                Ok(detail) => Outcome::Success {
                    output: CommandOutput::PlanNodeDetail {
                        detail: mapping::node_detail(&detail),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn get_plan_phase(&self, project_id: ProjectId, phase_id: PhaseId) -> Outcome {
        self.with_phase(project_id, phase_id, |project, id| async move {
            match self.plan.phase(project, id).await {
                Ok(detail) => Outcome::Success {
                    output: CommandOutput::PlanPhaseDetail {
                        detail: mapping::phase_detail(&detail),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn get_plan_progress(&self, project_id: ProjectId) -> Outcome {
        self.with_project_id(project_id, |id| async move {
            match self.plan.progress(id).await {
                Ok(report) => Outcome::Success {
                    output: CommandOutput::PlanProgress {
                        report: mapping::progress_report(&report),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn get_plan_layout(
        &self,
        project_id: ProjectId,
        collapsed: Vec<PlanNodeId>,
    ) -> Outcome {
        let ids = match collapsed
            .iter()
            .map(mapping::parse_plan_node_id)
            .collect::<Result<Vec<_>, _>>()
        {
            Ok(ids) => ids,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(project_id, |id| async move {
            match self.plan.layout(id, &ids).await {
                Ok(boxes) => Outcome::Success {
                    output: CommandOutput::PlanLayout {
                        layout: mapping::plan_layout(&boxes),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn upsert_plan_node(
        &self,
        project_id: ProjectId,
        node_id: Option<PlanNodeId>,
        input: PlanNodeInput,
    ) -> Outcome {
        let node = match node_id
            .as_ref()
            .map(mapping::parse_plan_node_id)
            .transpose()
        {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        let input = match mapping::node_input_in(input) {
            Ok(input) => input,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(project_id, |id| async move {
            match self.plan.upsert_node(id, node, input).await {
                Ok(saved) => Outcome::Success {
                    output: CommandOutput::PlanNode {
                        node: mapping::plan_node(&saved),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn delete_plan_node(
        &self,
        project_id: ProjectId,
        node_id: PlanNodeId,
        cascade: bool,
    ) -> Outcome {
        self.with_node(project_id, node_id, |project, id| async move {
            match self.plan.delete_node(project, id, cascade).await {
                Ok(count) => Outcome::Success {
                    output: CommandOutput::PlanDeleted {
                        deleted: mapping::plan_deleted(count),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn link_plan_nodes(&self, project_id: ProjectId, edge: PlanEdge) -> Outcome {
        self.mutate_edge(project_id, edge, true).await
    }

    pub(super) async fn unlink_plan_nodes(&self, project_id: ProjectId, edge: PlanEdge) -> Outcome {
        self.mutate_edge(project_id, edge, false).await
    }

    pub(super) async fn upsert_plan_phase(
        &self,
        project_id: ProjectId,
        phase_id: Option<PhaseId>,
        input: PlanPhaseInput,
    ) -> Outcome {
        let phase = match parse_optional_phase(phase_id.as_ref()) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        let input = mapping::phase_input_in(input);
        self.with_project_id(project_id, |id| async move {
            match self.plan.upsert_phase(id, phase, input).await {
                Ok(saved) => Outcome::Success {
                    output: CommandOutput::PlanPhase {
                        phase: mapping::plan_phase(&saved),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn delete_plan_phase(
        &self,
        project_id: ProjectId,
        phase_id: PhaseId,
        reassign_to: Option<PhaseId>,
    ) -> Outcome {
        let reassign = match parse_optional_phase(reassign_to.as_ref()) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_phase(project_id, phase_id, |project, id| async move {
            match self.plan.delete_phase(project, id, reassign).await {
                Ok(()) => done(),
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn set_task_plan(
        &self,
        project_id: ProjectId,
        task_id: TaskId,
        phase_id: Option<PhaseId>,
        node_ids: Vec<PlanNodeId>,
        estimate: Option<Estimate>,
    ) -> Outcome {
        let input = match mapping::task_plan_in(phase_id.as_ref(), &node_ids, estimate) {
            Ok(input) => input,
            Err(error) => return Outcome::Failure { error },
        };
        let task = match mapping::parse_task_id(&task_id) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(project_id, |id| async move {
            match self.plan.set_task_plan(id, task, input).await {
                Ok(saved) => Outcome::Success {
                    output: CommandOutput::Task {
                        task: mapping::task(&saved),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    async fn mutate_edge(&self, project_id: ProjectId, edge: PlanEdge, link: bool) -> Outcome {
        let edge = match mapping::plan_edge_in(&edge) {
            Ok(edge) => edge,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(project_id, |id| async move {
            let result = if link {
                self.plan.link(id, edge).await
            } else {
                self.plan.unlink(id, edge).await
            };
            match result {
                Ok(()) => done(),
                Err(err) => failure(err),
            }
        })
        .await
    }
}

fn parse_optional_phase(
    id: Option<&PhaseId>,
) -> Result<Option<kas_domain::PhaseId>, kas_protocol::ApiError> {
    id.map(mapping::parse_phase_id).transpose()
}

impl Handler {
    async fn with_node<F, Fut>(&self, project_id: ProjectId, node_id: PlanNodeId, f: F) -> Outcome
    where
        F: FnOnce(kas_domain::ProjectId, kas_domain::PlanNodeId) -> Fut,
        Fut: std::future::Future<Output = Outcome>,
    {
        match mapping::parse_plan_node_id(&node_id) {
            Ok(node) => {
                self.with_project_id(project_id, |project| f(project, node))
                    .await
            }
            Err(error) => Outcome::Failure { error },
        }
    }

    async fn with_phase<F, Fut>(&self, project_id: ProjectId, phase_id: PhaseId, f: F) -> Outcome
    where
        F: FnOnce(kas_domain::ProjectId, kas_domain::PhaseId) -> Fut,
        Fut: std::future::Future<Output = Outcome>,
    {
        match mapping::parse_phase_id(&phase_id) {
            Ok(phase) => {
                self.with_project_id(project_id, |project| f(project, phase))
                    .await
            }
            Err(error) => Outcome::Failure { error },
        }
    }
}
