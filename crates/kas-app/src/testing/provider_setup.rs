//! Scripted [`ProviderSetup`] that never spawns a provider CLI.

use crate::AppResult;
use crate::ports::{
    AccountLabel, AuthMethod, BinarySource, ProviderSetup, ProviderSetupState, ProviderSetupStatus,
    SetupProblem,
};
use crate::testing::util::lock;
use kas_domain::ProviderId;
use std::path::PathBuf;
use std::sync::Mutex;

/// Detection result returned by [`ScriptedProviderSetup`] for every available provider.
#[derive(Debug, Clone, Default)]
struct Script {
    found: Vec<(PathBuf, BinarySource)>,
    version: Option<String>,
    logged_in: bool,
    account: Option<AccountLabel>,
    problem: Option<SetupProblem>,
    adapter: AdapterPresence,
}

#[derive(Debug, Clone, Default)]
enum AdapterPresence {
    #[default]
    Present,
    Lacking,
    /// Lacking until this file exists.
    Expected(PathBuf),
}

/// In-memory provider probe. Tests set the fields; the service maps them to a card state.
#[derive(Default)]
pub struct ScriptedProviderSetup {
    script: Mutex<Script>,
}

impl ScriptedProviderSetup {
    /// Probe with no installs and no login.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the candidate list.
    pub fn set_found(&self, found: Vec<(PathBuf, BinarySource)>) {
        lock(&self.script).found = found;
    }

    /// Sets the version string reported for a probed binary.
    pub fn set_version(&self, version: Option<String>) {
        lock(&self.script).version = version;
    }

    /// Sets subscription login and the account label that goes with it.
    pub fn set_logged_in(&self, logged_in: bool, account: Option<AccountLabel>) {
        let mut script = lock(&self.script);
        script.logged_in = logged_in;
        script.account = account;
    }

    /// Says the adapter is not on this computer.
    pub fn set_lacks_adapter(&self) {
        lock(&self.script).adapter = AdapterPresence::Lacking;
    }

    /// Says the adapter is missing until `file` exists.
    pub fn set_adapter_file(&self, file: PathBuf) {
        lock(&self.script).adapter = AdapterPresence::Expected(file);
    }

    /// Sets a probe failure. `None` clears it.
    pub fn set_problem(&self, problem: Option<SetupProblem>) {
        lock(&self.script).problem = problem;
    }

    fn observation(&self, provider: &ProviderId) -> ProviderSetupStatus {
        let script = lock(&self.script);
        ProviderSetupStatus {
            version: script.version.clone(),
            found: script.found.clone(),
            auth: script.logged_in.then_some(AuthMethod::Subscription),
            account: script.account.clone(),
            problem: script.problem.clone(),
            ..ProviderSetupStatus::empty(provider.clone(), ProviderSetupState::NotInstalled)
        }
    }
}

#[async_trait::async_trait]
impl ProviderSetup for ScriptedProviderSetup {
    fn lacks_adapter(&self, _provider: &ProviderId) -> bool {
        match &lock(&self.script).adapter {
            AdapterPresence::Present => false,
            AdapterPresence::Lacking => true,
            AdapterPresence::Expected(file) => !file.is_file(),
        }
    }

    async fn status(&self, provider: &ProviderId) -> AppResult<ProviderSetupStatus> {
        Ok(self.observation(provider))
    }

    async fn use_binary(
        &self,
        provider: &ProviderId,
        _path: PathBuf,
    ) -> AppResult<ProviderSetupStatus> {
        self.status(provider).await
    }
}
