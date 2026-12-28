//! Provider registry used by serve and doctor.

use crate::fake_binary::{fake_binary_available, resolve_fake_binary};
use kas_app::SettingsRepo;
use kas_providers::ProviderClis;
use kas_providers::{AcpConnector, ProviderRegistry};
use std::path::PathBuf;
use std::sync::Arc;
use time::UtcOffset;

pub(super) fn build_registry(
    fake_bin: PathBuf,
    fake_script: Option<PathBuf>,
    local_offset: UtcOffset,
    fake_skills_dir: bool,
    clis: &ProviderClis,
) -> anyhow::Result<ProviderRegistry> {
    let mut registry = ProviderRegistry::with_builtins()
        .map_err(|err| anyhow::anyhow!("provider registry: {err}"))?
        .with_local_offset(local_offset)
        .with_clis(clis);
    if fake_binary_available(&fake_bin) {
        let mut profile = kas_providers::ProviderProfile::fake(fake_bin)
            .map_err(|err| anyhow::anyhow!("fake provider profile: {err}"))?;
        if let Some(script) = fake_script {
            profile = profile.with_script(script);
        }
        if fake_skills_dir {
            profile = profile.with_skills_dir(Some(".claude/skills"));
        }
        registry.insert(profile);
    }
    Ok(registry)
}

/// Builds a connector registry for [`crate::run_doctor`] (same profiles as serve).
pub(crate) fn doctor_connector(
    fake_binary: Option<PathBuf>,
    settings: Option<Arc<dyn SettingsRepo>>,
    clis: &ProviderClis,
    providers_root: Option<PathBuf>,
) -> anyhow::Result<AcpConnector> {
    let fake_bin = fake_binary.unwrap_or_else(resolve_fake_binary);
    // The CLI doctor is a short process; its probes are bounded and kill their own trees.
    let spawner = clis.guard(Arc::new(kas_runtime::ProcessTreeSpawner::new()));
    let mut registry = build_registry(fake_bin, None, UtcOffset::UTC, false, clis)?;
    if let Some(root) = providers_root {
        registry = registry.with_providers_root(root);
    }
    let mut connector = AcpConnector::new(registry).with_spawner(spawner);
    if let Some(settings) = settings {
        connector = connector.with_settings(settings);
    }
    Ok(connector)
}
