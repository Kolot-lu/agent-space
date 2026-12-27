//! Provider launch profiles (binary, args, env, transport, doctor checks).

mod capabilities;
mod check;
mod extra_dirs;
mod fake;
mod session_config;
mod setup_spec;
mod wiring;

pub use capabilities::{ProviderCapabilities, TransportKind};
pub use check::CheckCommand;
pub use extra_dirs::session_additional_directories;
pub use fake::FakeProfile;
pub use session_config::{ModeConfigMap, ModelConfigStyle};
pub use setup_spec::{
    AuthParseFn, AuthParseResult, HealthCheckFn, LaunchEnvKind, ProviderSetupSpec,
};

use crate::catalog::ModelCatalogEntry;
use kas_domain::{PermissionMode, ProviderId};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// How an agent binary is launched for a provider.
///
/// Profiles are data only: no process spawning happens here. Capability quirks and ACP
/// config mapping live in the crate-private `profiles` module. Capability flags live on
/// [`ProviderCapabilities`] (not `match`es on provider names elsewhere).
#[derive(Clone)]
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
    /// ACP `mode` / `model` config mapping; `None` skips `session/set_config_option`.
    mode_config: Option<ModeConfigMap>,
    /// ACP `model` config mapping style; paired with [`Self::mode_config`].
    model_config: Option<ModelConfigStyle>,
    /// ACP config id that carries the reasoning effort (session-wide); `None` sends no effort.
    effort_config: Option<&'static str>,
    /// Detect / auth / launch wiring (setup + doctor); `None` for test-only profiles.
    setup: Option<ProviderSetupSpec>,
    /// Maps KAS permission mode onto process env for spawn (provider-specific).
    permission_env: Option<fn(PermissionMode) -> BTreeMap<String, String>>,
}

impl PartialEq for ProviderProfile {
    fn eq(&self, other: &Self) -> bool {
        self.provider == other.provider
            && self.binary == other.binary
            && self.args == other.args
            && self.env == other.env
            && self.transport == other.transport
            && self.acp_available == other.acp_available
            && self.headless_binary == other.headless_binary
            && self.headless_args == other.headless_args
            && self.status_check == other.status_check
            && self.login_fix_hint == other.login_fix_hint
            && self.capabilities == other.capabilities
            && self.fallback_models == other.fallback_models
            && self.mode_config == other.mode_config
            && self.model_config == other.model_config
            && self.effort_config == other.effort_config
            && self.setup == other.setup
            && self.permission_env.map(|f| f as usize) == other.permission_env.map(|f| f as usize)
    }
}

impl Eq for ProviderProfile {}

impl std::fmt::Debug for ProviderProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProviderProfile")
            .field("provider", &self.provider)
            .field("binary", &self.binary)
            .field("args", &self.args)
            .field("transport", &self.transport)
            .field("acp_available", &self.acp_available)
            .field("capabilities", &self.capabilities)
            .field("mode_config", &self.mode_config)
            .field("model_config", &self.model_config)
            .field("effort_config", &self.effort_config)
            .field("setup", &self.setup)
            .field("has_permission_env", &self.permission_env.is_some())
            .finish_non_exhaustive()
    }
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
            mode_config: None,
            model_config: None,
            effort_config: None,
            setup: None,
            permission_env: None,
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

    /// Moves the binaries to the files of the same name in `dir`.
    pub(crate) fn look_only_in(&mut self, dir: &std::path::Path) {
        let moved = |binary: &PathBuf| binary.file_name().map(|name| dir.join(name));
        if let Some(binary) = moved(&self.binary) {
            self.binary = binary;
        }
        self.headless_binary = self.headless_binary.as_ref().and_then(moved);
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

    /// Static model catalog used when discovery / cache is empty.
    #[must_use]
    pub fn fallback_models(&self) -> &[ModelCatalogEntry] {
        &self.fallback_models
    }
}
