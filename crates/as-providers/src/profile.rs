//! Provider launch profiles (binary, args, env, transport, doctor checks).

use crate::catalog::ModelCatalogEntry;
use as_domain::{DomainError, ModelId, ProviderId, ReasoningEffort};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Which transport a profile prefers for live sessions.
///
/// Headless is also available as a fallback when [`ProviderProfile::acp_available`] is false.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransportKind {
    /// Agent Client Protocol over stdio (default for Claude/Cursor).
    Acp,
    /// One-shot `-p` + NDJSON stream (fallback).
    Headless,
}

/// Doctor / login probe argv relative to a resolved binary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckCommand {
    /// Executable path or bare name (e.g. `cursor-agent`, `claude`).
    binary: PathBuf,
    /// Arguments after the binary (e.g. `status --format json`).
    args: Vec<String>,
}

impl CheckCommand {
    /// Builds a check command.
    #[must_use]
    pub fn new(binary: PathBuf, args: Vec<String>) -> Self {
        Self { binary, args }
    }

    /// Executable path or name.
    #[must_use]
    pub fn binary(&self) -> &PathBuf {
        &self.binary
    }

    /// Arguments after the binary.
    #[must_use]
    pub fn args(&self) -> &[String] {
        &self.args
    }
}

/// Feature flags for a provider, stored as profile data (not `match`es on provider names).
///
/// Independent flags by design (ARCHITECTURE §9); not a state machine.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ProviderCapabilities {
    /// Whether the agent accepts HTTP/SSE/ACP MCP servers on `session/new`.
    supports_mcp: bool,
    /// Whether the agent uses ACP `terminal/create` (not its own shell tool).
    supports_terminal: bool,
    /// Whether ACP `session/load` works for this agent.
    supports_load: bool,
    /// Mid-turn steering (inject input while a prompt is running). Not wired yet; stay false.
    supports_steering: bool,
}

impl ProviderCapabilities {
    /// All flags false (safe default for unknown providers).
    #[must_use]
    pub const fn none() -> Self {
        Self {
            supports_mcp: false,
            supports_terminal: false,
            supports_load: false,
            supports_steering: false,
        }
    }

    /// Sets whether MCP servers can be injected on `session/new`.
    #[must_use]
    pub const fn with_mcp(mut self, supports: bool) -> Self {
        self.supports_mcp = supports;
        self
    }

    /// Sets whether ACP `terminal/create` is used.
    #[must_use]
    pub const fn with_terminal(mut self, supports: bool) -> Self {
        self.supports_terminal = supports;
        self
    }

    /// Sets whether ACP `session/load` works.
    #[must_use]
    pub const fn with_load(mut self, supports: bool) -> Self {
        self.supports_load = supports;
        self
    }

    /// Sets mid-turn steering support.
    #[must_use]
    pub const fn with_steering(mut self, supports: bool) -> Self {
        self.supports_steering = supports;
        self
    }

    /// Whether MCP servers can be injected on `session/new`.
    #[must_use]
    pub const fn supports_mcp(&self) -> bool {
        self.supports_mcp
    }

    /// Whether the agent uses ACP `terminal/create`.
    #[must_use]
    pub const fn supports_terminal(&self) -> bool {
        self.supports_terminal
    }

    /// Whether ACP `session/load` works for this agent.
    #[must_use]
    pub const fn supports_load(&self) -> bool {
        self.supports_load
    }

    /// Whether mid-turn steering is supported.
    #[must_use]
    pub const fn supports_steering(&self) -> bool {
        self.supports_steering
    }
}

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

    /// Built-in scripted ACP agent used by tests (`fake-acp-agent`).
    ///
    /// Pass the absolute path to the `fake-acp-agent` binary. Optional script path is passed as
    /// `FAKE_ACP_SCRIPT` (see the binary `--help`). MCP is enabled so coordinator-filter tests
    /// can use `fake` as a coordinator provider.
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
        .with_fallback_models(fake_fallback_models()?))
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
    use as_domain::ProviderId;
    use std::collections::BTreeMap;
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
