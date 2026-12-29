//! [`ProviderSetup`](kas_app::ProviderSetup) over filesystem detection and a CLI probe.

use super::detect::{SearchRoots, detect_installs};
use super::probe::{ProbeReport, ProcessSetupProbe};
use crate::known;
use crate::profiles::{AdapterLookup, setup_spec_for};
use kas_app::{
    AppResult, AuthMethod, BinarySource, ProcessSpawner, ProviderSetup, ProviderSetupState,
    ProviderSetupStatus, SettingsRepo, SetupProblem,
};
use kas_domain::ProviderId;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Detection plus an injectable probe. The service applies API keys and persistence.
pub struct ProfileProviderSetup {
    roots: SearchRoots,
    probe: ProcessSetupProbe,
    settings: Arc<dyn SettingsRepo>,
    adapter: AdapterLookup,
}

impl ProfileProviderSetup {
    /// Production setup: detect on `roots` and probe the real CLI through `spawner`.
    #[must_use]
    pub fn new(
        settings: Arc<dyn SettingsRepo>,
        roots: SearchRoots,
        spawner: Arc<dyn ProcessSpawner>,
    ) -> Self {
        Self {
            roots,
            probe: ProcessSetupProbe::new(spawner),
            settings,
            adapter: AdapterLookup::default(),
        }
    }

    /// Where KAS keeps its own downloads. With it, a missing adapter is reported.
    #[must_use]
    pub fn with_providers_root(mut self, providers_root: PathBuf) -> Self {
        self.adapter = self.adapter.in_root(providers_root);
        self
    }

    fn empty(&self, provider: &ProviderId) -> ProviderSetupStatus {
        ProviderSetupStatus {
            found: detect_installs(provider, &self.roots),
            ..ProviderSetupStatus::empty(provider.clone(), ProviderSetupState::NotInstalled)
        }
    }

    async fn fill_probe(
        &self,
        provider: &ProviderId,
        path: &Path,
        status: &mut ProviderSetupStatus,
    ) -> AppResult<()> {
        if !path.is_file() {
            status.problem = Some(SetupProblem::program_missing(
                known::display_name(provider.as_str()),
                path,
            ));
            return Ok(());
        }
        let report = self.probe.probe(provider, path).await?;
        apply_report(status, report);
        Ok(())
    }
}

fn apply_report(status: &mut ProviderSetupStatus, report: ProbeReport) {
    status.version = report.version;
    status.account = report.account;
    status.problem = report.problem;
    if report.logged_in {
        status.auth = Some(AuthMethod::Subscription);
    }
}

fn source_for(path: &Path, found: &[(PathBuf, BinarySource)]) -> BinarySource {
    found
        .iter()
        .find(|(candidate, _)| candidate == path)
        .map_or(BinarySource::UserInstall, |(_, source)| *source)
}

#[async_trait::async_trait]
impl ProviderSetup for ProfileProviderSetup {
    fn lacks_adapter(&self, provider: &ProviderId) -> bool {
        setup_spec_for(provider.as_str()).is_some_and(|setup| setup.kas_adapter)
            && self.adapter.lacks_adapter()
    }

    async fn status(&self, provider: &ProviderId) -> AppResult<ProviderSetupStatus> {
        let mut status = self.empty(provider);
        let chosen = self.settings.provider_binary(provider).await?;
        if let Some(path) = chosen {
            self.fill_probe(provider, &path, &mut status).await?;
            let source = source_for(&path, &status.found);
            status.binary = Some((path, source));
        }
        Ok(status)
    }

    async fn use_binary(
        &self,
        provider: &ProviderId,
        path: PathBuf,
    ) -> AppResult<ProviderSetupStatus> {
        let mut status = self.empty(provider);
        self.fill_probe(provider, &path, &mut status).await?;
        let source = source_for(&path, &status.found);
        status.binary = Some((path, source));
        Ok(status)
    }
}
