//! [`ProviderSetup`](kas_app::ProviderSetup) over filesystem detection and a CLI probe.

use super::detect::{SearchRoots, detect_installs};
use super::probe::{ProbeReport, ProcessSetupProbe};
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
        }
    }

    fn empty(&self, provider: &ProviderId) -> ProviderSetupStatus {
        ProviderSetupStatus {
            provider: provider.clone(),
            state: ProviderSetupState::NotInstalled,
            version: None,
            binary: None,
            found: detect_installs(provider, &self.roots),
            auth: None,
            account: None,
            problem: None,
            install: None,
            sign_in: None,
        }
    }

    async fn fill_probe(
        &self,
        provider: &ProviderId,
        path: &Path,
        status: &mut ProviderSetupStatus,
    ) -> AppResult<()> {
        if !path.is_file() {
            status.problem = Some(SetupProblem {
                message: format!("binary not found at {}", path.display()),
                fix_command: None,
            });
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
