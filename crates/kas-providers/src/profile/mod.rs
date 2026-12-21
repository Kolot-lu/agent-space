//! Provider launch profiles (binary, args, env, transport, doctor checks).

mod capabilities;
mod check;
mod extra_dirs;
mod fake;

pub use capabilities::{ProviderCapabilities, TransportKind};
pub use check::CheckCommand;
pub use extra_dirs::session_additional_directories;
pub use fake::FakeProfile;

use crate::catalog::ModelCatalogEntry;
use kas_domain::ProviderId;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// How an agent binary is launched for a provider.
///
/// Profiles are data only: no process spawning happens here. Capability quirks and ACP
/// config mapping live in the crate-private `profiles` module. Capability flags live on
/// [`ProviderCapabilities`] (not `match`es on provider names elsewhere).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderProfile {
    provider: ProviderId,
    binary: PathBuf,
    args: Vec<String>,
    env: BTreeMap<String, String>,
    transport: TransportKind,
    /// When false, connectors should use the headless `-p` path instead of ACP.
    acp_available: bool,
    /// Binary for headless launches; `None` means reuse [`Self::binary`].
    headless_binary: Option<PathBuf>,
    /// Headless argv before the prompt (e.g. `-p --trust --output-format stream-json`).
    headless_args: Vec<String>,
    /// Optional Doctor login/status probe (`cursor-agent status`, `claude auth status`, …).
    status_check: Option<CheckCommand>,
    /// Hint shown when login fails (e.g. `run cursor-agent login`).
    login_fix_hint: Option<String>,
    capabilities: ProviderCapabilities,
    /// Static model catalog used when discovery / cache has nothing yet.
    fallback_models: Vec<ModelCatalogEntry>,
}

impl ProviderProfile {
    /// Builds a profile from already-validated parts (ACP defaults).
    ///
    /// Capability flags default to all-false (safe); set them with [`Self::with_capabilities`]
    /// or the `with_supports_*` builders.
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
            transport: TransportKind::Acp,
            acp_available: true,
            headless_binary: None,
            headless_args: Vec::new(),
            status_check: None,
            login_fix_hint: None,
            capabilities: ProviderCapabilities::none(),
            fallback_models: Vec::new(),
        }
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

    /// Sets preferred transport (does not clear headless args).
    #[must_use]
    pub fn with_transport(mut self, transport: TransportKind) -> Self {
        self.transport = transport;
        self
    }

    /// Marks whether ACP is usable; when false, headless fallback should be selected.
    #[must_use]
    pub fn with_acp_available(mut self, available: bool) -> Self {
        self.acp_available = available;
        self
    }

    /// Configures headless `-p` launch data (binary override + args before the prompt).
    #[must_use]
    pub fn with_headless(mut self, binary: Option<PathBuf>, args: Vec<String>) -> Self {
        self.headless_binary = binary;
        self.headless_args = args;
        self
    }

    /// Attaches Doctor status/login probe argv as profile data.
    #[must_use]
    pub fn with_status_check(mut self, check: CheckCommand) -> Self {
        self.status_check = Some(check);
        self
    }

    /// Fix hint when the status check reports not logged in.
    #[must_use]
    pub fn with_login_fix_hint(mut self, hint: impl Into<String>) -> Self {
        self.login_fix_hint = Some(hint.into());
        self
    }

    /// Replaces the full capability set.
    #[must_use]
    pub fn with_capabilities(mut self, capabilities: ProviderCapabilities) -> Self {
        self.capabilities = capabilities;
        self
    }

    /// Marks whether MCP servers can be injected on `session/new`.
    #[must_use]
    pub fn with_supports_mcp(mut self, supports: bool) -> Self {
        self.capabilities = self.capabilities.with_mcp(supports);
        self
    }

    /// Marks whether ACP `terminal/create` is used (vs the agent's own shell tool).
    #[must_use]
    pub fn with_supports_terminal(mut self, supports: bool) -> Self {
        self.capabilities = self.capabilities.with_terminal(supports);
        self
    }

    /// Marks whether ACP `session/load` works for this agent.
    #[must_use]
    pub fn with_supports_load(mut self, supports: bool) -> Self {
        self.capabilities = self.capabilities.with_load(supports);
        self
    }

    /// Marks mid-turn steering support (inject input while a prompt runs).
    #[must_use]
    pub fn with_supports_steering(mut self, supports: bool) -> Self {
        self.capabilities = self.capabilities.with_steering(supports);
        self
    }

    /// Sets the worktree skills folder (`None` disables native skill copies).
    #[must_use]
    pub fn with_skills_dir(mut self, dir: Option<&'static str>) -> Self {
        self.capabilities = self.capabilities.with_skills_dir(dir);
        self
    }

    /// Replaces the static model catalog fallback list.
    #[must_use]
    pub fn with_fallback_models(mut self, models: Vec<ModelCatalogEntry>) -> Self {
        self.fallback_models = models;
        self
    }

    /// Provider this profile belongs to.
    #[must_use]
    pub fn provider(&self) -> &ProviderId {
        &self.provider
    }

    /// Executable path or name for the preferred (usually ACP) launch.
    #[must_use]
    pub fn binary(&self) -> &PathBuf {
        &self.binary
    }

    /// Extra argv after the binary for the preferred launch.
    #[must_use]
    pub fn args(&self) -> &[String] {
        &self.args
    }

    /// Environment variables for the child.
    #[must_use]
    pub fn env(&self) -> &BTreeMap<String, String> {
        &self.env
    }

    /// Preferred transport for this profile.
    #[must_use]
    pub fn transport(&self) -> TransportKind {
        self.transport
    }

    /// Whether ACP should be used; false forces the headless connector.
    #[must_use]
    pub fn acp_available(&self) -> bool {
        self.acp_available
    }

    /// True when live sessions should use [`crate::HeadlessConnector`].
    #[must_use]
    pub fn uses_headless(&self) -> bool {
        !self.acp_available || self.transport == TransportKind::Headless
    }

    /// Binary used for headless `-p` launches.
    #[must_use]
    pub fn headless_binary(&self) -> &PathBuf {
        self.headless_binary.as_ref().unwrap_or(&self.binary)
    }

    /// Headless argv before the prompt string.
    #[must_use]
    pub fn headless_args(&self) -> &[String] {
        &self.headless_args
    }

    /// Optional status/login probe command.
    #[must_use]
    pub fn status_check(&self) -> Option<&CheckCommand> {
        self.status_check.as_ref()
    }

    /// Optional Doctor fix hint for login.
    #[must_use]
    pub fn login_fix_hint(&self) -> Option<&str> {
        self.login_fix_hint.as_deref()
    }

    /// Capability flags for this provider.
    #[must_use]
    pub fn capabilities(&self) -> &ProviderCapabilities {
        &self.capabilities
    }

    /// Whether MCP servers can be injected on `session/new`.
    #[must_use]
    pub fn supports_mcp(&self) -> bool {
        self.capabilities.supports_mcp()
    }

    /// Whether the agent uses ACP `terminal/create`.
    #[must_use]
    pub fn supports_terminal(&self) -> bool {
        self.capabilities.supports_terminal()
    }

    /// Whether ACP `session/load` works for this agent.
    #[must_use]
    pub fn supports_load(&self) -> bool {
        self.capabilities.supports_load()
    }

    /// Whether mid-turn steering is supported (always false until wired).
    #[must_use]
    pub fn supports_steering(&self) -> bool {
        self.capabilities.supports_steering()
    }

    /// Native skills folder inside a worktree, when the provider loads skills from disk.
    #[must_use]
    pub fn skills_dir(&self) -> Option<&'static str> {
        self.capabilities.skills_dir()
    }

    /// Static model catalog used when discovery / cache is empty.
    #[must_use]
    pub fn fallback_models(&self) -> &[ModelCatalogEntry] {
        &self.fallback_models
    }

    /// Defaults observed for ACP adapters: MCP and session/load on; terminal and steering off.
    #[cfg(test)]
    pub(crate) fn assert_mcp_load_capabilities(&self) {
        assert!(self.supports_mcp());
        assert!(self.supports_load());
        assert!(!self.supports_terminal());
        assert!(!self.supports_steering());
    }
}
