//! Persistence port for the built-in plan tree, edges and phases.

use crate::AppResult;
use kas_domain::{Phase, PhaseId, PlanEdge, PlanNode, PlanNodeId, ProjectId};

/// Store for plan nodes, edges and phases of a project.
#[async_trait::async_trait]
pub trait PlanRepo: Send + Sync {
    /// Upserts a node by id.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save_node(&self, node: &PlanNode) -> AppResult<()>;

    /// Deletes `ids` in `project` and every edge that touches those nodes.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn delete_nodes(&self, project: ProjectId, ids: &[PlanNodeId]) -> AppResult<()>;

    /// Lists nodes of `project` ordered by parent, then `order`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn nodes(&self, project: ProjectId) -> AppResult<Vec<PlanNode>>;

    /// Inserts `edge` if it is not already stored.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save_edge(&self, project: ProjectId, edge: &PlanEdge) -> AppResult<()>;

    /// Removes `edge` from `project` when present.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn delete_edge(&self, project: ProjectId, edge: &PlanEdge) -> AppResult<()>;

    /// Lists edges of `project`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn edges(&self, project: ProjectId) -> AppResult<Vec<PlanEdge>>;

    /// Upserts a phase by id.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save_phase(&self, phase: &Phase) -> AppResult<()>;

    /// Deletes a phase by id.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] when the id is missing, or storage failures.
    async fn delete_phase(&self, project: ProjectId, id: PhaseId) -> AppResult<()>;

    /// Lists phases of `project` ordered by number.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn phases(&self, project: ProjectId) -> AppResult<Vec<Phase>>;
}
