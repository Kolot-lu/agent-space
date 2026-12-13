//! Default models for coordinator and worker spawns.

use crate::ModelChoice;

/// Default models for starting the project coordinator and workers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelDefaults {
    /// Default model when starting the project coordinator.
    pub coordinator: ModelChoice,
    /// Default model when starting a worker without an override.
    pub worker: ModelChoice,
}
