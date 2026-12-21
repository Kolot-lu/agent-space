//! Shared builder for ACP CLI profiles that launch `<binary> acp`.

use crate::catalog::ModelCatalogEntry;
use crate::profile::{
    CheckCommand, ModeConfigMap, ModelConfigStyle, ProviderCapabilities, ProviderProfile,
    ProviderSetupSpec,
};
use kas_domain::{DomainError, ProviderId};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Inputs for [`build_acp_cli_profile`].
pub(crate) struct AcpCliProfileParts {
    pub provider_id: &'static str,
    pub binary: PathBuf,
    pub status_args: Vec<String>,
    pub login_fix_hint: &'static str,
    pub capabilities: ProviderCapabilities,
    pub modes: ModeConfigMap,
    pub models: ModelConfigStyle,
    pub setup: ProviderSetupSpec,
    pub fallback_models: Vec<ModelCatalogEntry>,
}

/// Builds a profile that spawns `binary acp` with status check, capabilities, and setup.
pub(crate) fn build_acp_cli_profile(
    parts: AcpCliProfileParts,
) -> Result<ProviderProfile, DomainError> {
    Ok(ProviderProfile::new(
        ProviderId::new(parts.provider_id)?,
        parts.binary.clone(),
        vec!["acp".to_owned()],
        BTreeMap::new(),
    )
    .with_status_check(CheckCommand::new(parts.binary, parts.status_args))
    .with_login_fix_hint(parts.login_fix_hint)
    .with_capabilities(parts.capabilities)
    .with_mode_config(parts.modes)
    .with_model_config(parts.models)
    .with_setup(parts.setup)
    .with_fallback_models(parts.fallback_models))
}
