//! Mode / model / setup / permission-env / capability accessors on [`super::ProviderProfile`].

use super::ProviderProfile;
use super::session_config::{ModeConfigMap, ModelConfigStyle};
use super::setup_spec::ProviderSetupSpec;
use kas_domain::{ModelId, PermissionMode};
use std::collections::BTreeMap;

impl ProviderProfile {
    /// Attaches ACP permission/mode mapping data.
    #[must_use]
    pub fn with_mode_config(mut self, map: ModeConfigMap) -> Self {
        self.mode_config = Some(map);
        self
    }

    /// Attaches ACP model config mapping style.
    #[must_use]
    pub fn with_model_config(mut self, style: ModelConfigStyle) -> Self {
        self.model_config = Some(style);
        self
    }

    /// Names the ACP config option that sets the reasoning effort at session start.
    #[must_use]
    pub fn with_effort_config(mut self, config_id: &'static str) -> Self {
        self.effort_config = Some(config_id);
        self
    }

    /// Attaches detect / auth / launch setup data.
    #[must_use]
    pub fn with_setup(mut self, setup: ProviderSetupSpec) -> Self {
        self.setup = Some(setup);
        self
    }

    /// Attaches a function that maps KAS permission mode onto launch env overrides.
    #[must_use]
    pub fn with_permission_env(
        mut self,
        map: fn(PermissionMode) -> BTreeMap<String, String>,
    ) -> Self {
        self.permission_env = Some(map);
        self
    }

    /// Marks whether MCP servers can be injected on `session/new`.
    #[must_use]
    pub fn with_supports_mcp(mut self, supports: bool) -> Self {
        self.capabilities = self.capabilities.with_mcp(supports);
        self
    }

    /// Marks whether finished context compactions are signalled on the wire.
    #[must_use]
    pub fn with_compaction_signal(mut self, signal: bool) -> Self {
        self.capabilities = self.capabilities.with_compaction_signal(signal);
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

    /// ACP `mode` mapping, when this provider supports `session/set_config_option` for mode.
    #[must_use]
    pub fn mode_config(&self) -> Option<ModeConfigMap> {
        self.mode_config
    }

    /// ACP `model` mapping style, when configured.
    #[must_use]
    pub fn model_config(&self) -> Option<ModelConfigStyle> {
        self.model_config
    }

    /// ACP config id for the reasoning effort, when the provider takes one.
    #[must_use]
    pub fn effort_config(&self) -> Option<&'static str> {
        self.effort_config
    }

    /// Setup / detect / auth wiring, when this is a real (non-test) provider.
    #[must_use]
    pub fn setup(&self) -> Option<&ProviderSetupSpec> {
        self.setup.as_ref()
    }

    /// Resolves the ACP `mode` config value from profile data.
    #[must_use]
    pub fn mode_config_value(&self, mode: PermissionMode) -> Option<&'static str> {
        self.mode_config.map(|map| map.value(mode))
    }

    /// Resolves the ACP `model` config value from profile data.
    #[must_use]
    pub fn model_config_value(&self, model: &ModelId) -> Option<String> {
        self.model_config.map(|style| style.value(model))
    }

    /// Whether `mode` is allowed for this provider (see capabilities).
    #[must_use]
    pub fn supports_permission_mode(&self, mode: PermissionMode) -> bool {
        self.capabilities.supports_permission_mode(mode)
    }

    /// Launch env overrides for `mode` (e.g. `OPENCODE_CONFIG_CONTENT`), when configured.
    #[must_use]
    pub fn permission_launch_env(&self, mode: PermissionMode) -> BTreeMap<String, String> {
        self.permission_env.map_or_default(|map| map(mode))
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

    /// Defaults observed for ACP adapters: MCP and session/load on; terminal and steering off.
    #[cfg(test)]
    pub(crate) fn assert_mcp_load_capabilities(&self) {
        assert!(self.supports_mcp());
        assert!(self.supports_load());
        assert!(!self.supports_terminal());
        assert!(!self.supports_steering());
    }
}
