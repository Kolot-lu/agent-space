//! Built-in scripted ACP agent profile (`fake-acp-agent`).

use super::ProviderProfile;
use crate::catalog::ModelCatalogEntry;
use kas_domain::{DomainError, ModelId, ProviderId, ReasoningEffort};
use std::collections::BTreeMap;
use std::path::PathBuf;

impl ProviderProfile {
    /// Built-in scripted ACP agent used by tests (`fake-acp-agent`).
    ///
    /// Pass the absolute path to the `fake-acp-agent` binary. Optional script path is passed as
    /// `FAKE_ACP_SCRIPT` (see the binary `--help`). MCP is enabled so coordinator-filter tests
    /// can use `fake` as a coordinator provider. Steering is allowed; the script decides whether
    /// the agent advertises it.
    ///
    /// # Errors
    /// Returns [`DomainError`] if the built-in `fake` provider id fails validation (it should not).
    pub fn fake(binary: PathBuf) -> Result<Self, DomainError> {
        Ok(Self::new(
            ProviderId::new("fake")?,
            binary,
            Vec::new(),
            BTreeMap::new(),
        )
        .with_supports_mcp(true)
        .with_supports_load(true)
        .with_compaction_signal(true)
        .with_supports_steering(true)
        .with_fallback_models(fake_fallback_models()?))
    }
}

/// Alias kept for call sites that want an explicit “fake profile” name.
pub type FakeProfile = ProviderProfile;

fn fake_fallback_models() -> Result<Vec<ModelCatalogEntry>, DomainError> {
    Ok(vec![
        ModelCatalogEntry::new(ModelId::new("fake-model")?),
        ModelCatalogEntry::new(ModelId::new("fake-reasoner")?).with_reasoning_efforts(vec![
            ReasoningEffort::new("low")?,
            ReasoningEffort::new("medium")?,
            ReasoningEffort::new("high")?,
        ]),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn new_defaults_capabilities_to_false() {
        let profile = ProviderProfile::new(
            ProviderId::new("custom").expect("id"),
            PathBuf::from("bin"),
            Vec::new(),
            BTreeMap::new(),
        );
        assert!(!profile.supports_mcp());
        assert!(!profile.supports_terminal());
        assert!(!profile.supports_load());
        assert!(!profile.supports_steering());
    }

    #[test]
    fn fake_enables_mcp_and_load() {
        let profile = ProviderProfile::fake(PathBuf::from("fake-acp-agent")).expect("fake");
        profile.assert_mcp_load_capabilities();
    }
}
