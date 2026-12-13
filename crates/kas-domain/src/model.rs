//! Model selection value for an agent.

use crate::{ModelId, ProviderId, ReasoningEffort};
use serde::{Deserialize, Serialize};

/// Concrete model selection: provider, model id and optional reasoning effort.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ModelChoice {
    /// Provider that serves the model.
    pub provider: ProviderId,
    /// Model identifier within the provider.
    pub model: ModelId,
    /// Optional reasoning effort hint for the provider.
    pub reasoning_effort: Option<ReasoningEffort>,
}
