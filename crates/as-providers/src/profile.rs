//! Provider launch profiles (binary, args, env).

use as_domain::{DomainError, ProviderId};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// How an agent binary is launched for a provider.
///
/// Profiles are data only: no process spawning happens here. Capability quirks and ACP
/// config mapping live in the crate-private `profiles` module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderProfile {
    provider: ProviderId,
    binary: PathBuf,
    args: Vec<String>,
    env: BTreeMap<String, String>,
}

impl ProviderProfile {
    /// Builds a profile from already-validated parts.
    #[must_use]
    pub fn new(
        provider: ProviderId,
        binary: PathBuf,
        args: Vec<String>,
        env: BTreeMap<String, String>,
    ) -> Self {
        Self {
            provider,
            binary,
            args,
            env,
        }
    }

    /// Built-in scripted ACP agent used by tests (`fake-acp-agent`).
    ///
    /// Pass the absolute path to the `fake-acp-agent` binary. Optional script path is passed as
    /// `FAKE_ACP_SCRIPT` (see the binary `--help`).
    ///
    /// # Errors
    /// Returns [`DomainError`] if the built-in `fake` provider id fails validation (it should not).
    pub fn fake(binary: PathBuf) -> Result<Self, DomainError> {
        Ok(Self::new(
            ProviderId::new("fake")?,
            binary,
            Vec::new(),
            BTreeMap::new(),
        ))
    }

    /// Sets `FAKE_ACP_SCRIPT` for the fake agent process.
    #[must_use]
    pub fn with_script(mut self, script: impl AsRef<std::path::Path>) -> Self {
        self.env.insert(
            "FAKE_ACP_SCRIPT".to_owned(),
            script.as_ref().display().to_string(),
        );
        self
    }

    /// Provider this profile belongs to.
    #[must_use]
    pub fn provider(&self) -> &ProviderId {
        &self.provider
    }

    /// Executable path or name.
    #[must_use]
    pub fn binary(&self) -> &PathBuf {
        &self.binary
    }

    /// Extra argv after the binary.
    #[must_use]
    pub fn args(&self) -> &[String] {
        &self.args
    }

    /// Environment variables for the child.
    #[must_use]
    pub fn env(&self) -> &BTreeMap<String, String> {
        &self.env
    }
}

/// Alias kept for call sites that want an explicit “fake profile” name.
pub type FakeProfile = ProviderProfile;
