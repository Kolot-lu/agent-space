//! Persistence for per-project autonomy policy and run state.

use crate::AppResult;
use kas_domain::{AutonomyPolicy, AutonomyState, ProjectId};

/// Persistence for autonomy policy and state of a project.
#[async_trait::async_trait]
pub trait AutonomyRepo: Send + Sync {
    /// Loads policy and state; missing rows yield `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get(&self, project: ProjectId) -> AppResult<Option<(AutonomyPolicy, AutonomyState)>>;

    /// Upserts policy and state for `project`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save(
        &self,
        project: ProjectId,
        policy: &AutonomyPolicy,
        state: &AutonomyState,
    ) -> AppResult<()>;
}
