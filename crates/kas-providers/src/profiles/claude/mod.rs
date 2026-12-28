//! Claude provider profile: launches `claude-agent-acp` (ACP adapter for Claude Code).
//!
//! # Binary resolution
//!
//! 1. `KAS_CLAUDE_ACP` — absolute path override (tests / custom installs).
//! 2. `claude-agent-acp` on `PATH`.
//! 3. `./node_modules/.bin/claude-agent-acp` relative to the process cwd (local `npm i
//!    @agentclientprotocol/claude-agent-acp`).
//!
//! Install globally with `npm i -g @agentclientprotocol/claude-agent-acp`, or use `npx
//! @agentclientprotocol/claude-agent-acp` as a one-off (then set `KAS_CLAUDE_ACP`
//! to the resolved binary). The adapter drives the user's `claude` CLI; when
//! `CLAUDE_CODE_EXECUTABLE` is set in the parent environment it is passed through.
//!
//! # Session config (`session/set_config_option`)
//!
//! After `session/new`, the connector applies profile [`ModeConfigMap`] /
//! [`ModelConfigStyle`] data (`CLAUDE_MODE_CONFIG` + passthrough model ids).
//!
//! Claude modes: `default` (Manual prompts), `acceptEdits`, `plan`, `auto`,
//! `bypassPermissions`. Domain [`PermissionMode`] maps to the first three product modes.

mod adapter;
mod setup;

pub(crate) use adapter::AdapterLookup;
pub use adapter::{ADAPTER_ONLY_DIR, adapter_file_name, managed_adapter};

pub(crate) use setup::CLAUDE_SETUP;

use crate::catalog::ModelCatalogEntry;
use crate::limits::LimitDialect;
use crate::profile::{
    CheckCommand, ModeConfigMap, ModelConfigStyle, ProviderCapabilities, ProviderProfile,
};
use crate::profiles::path_util::{find_on_path, resolve_env_override};
use kas_app::EnvDenyStyle;
use kas_domain::{DomainError, ModelId, ProviderId, ReasoningEffort};
use std::collections::BTreeMap;
use std::env;
use std::path::PathBuf;

pub(crate) const BINARY_NAME: &str = "claude-agent-acp";
pub(crate) const OVERRIDE_ENV: &str = "KAS_CLAUDE_ACP";
pub(crate) const CLAUDE_CODE_EXECUTABLE_ENV: &str = "CLAUDE_CODE_EXECUTABLE";

/// ACP mode ids from Claude `session/new` recordings.
pub(crate) const CLAUDE_MODE_CONFIG: ModeConfigMap = ModeConfigMap {
    manual: "default",
    accept_edits: "acceptEdits",
    auto: "auto",
};

impl ProviderProfile {
    /// Built-in Claude ACP profile (`claude-agent-acp`).
    ///
    /// Resolves the adapter binary (see module docs). Passes through
    /// `CLAUDE_CODE_EXECUTABLE` when present in the current process environment.
    ///
    /// # Errors
    /// Returns [`DomainError`] if the `claude` provider id fails validation (it should not).
    pub fn claude() -> Result<Self, DomainError> {
        let binary = resolve_claude_acp_binary().unwrap_or_else(|| PathBuf::from(BINARY_NAME));
        let mut env = BTreeMap::new();
        if let Ok(claude_cli) = env::var(CLAUDE_CODE_EXECUTABLE_ENV) {
            env.insert(CLAUDE_CODE_EXECUTABLE_ENV.to_owned(), claude_cli);
        }
        let headless_cli = find_on_path("claude").unwrap_or_else(|| PathBuf::from("claude"));
        // Capabilities observed for Claude ACP: MCP + session/load work; terminal/create unused;
        // mid-turn steering via `_session/steering`.
        Ok(
            Self::new(ProviderId::new("claude")?, binary, Vec::new(), env)
                .with_headless(
                    Some(headless_cli.clone()),
                    vec![
                        "-p".to_owned(),
                        "--output-format".to_owned(),
                        "stream-json".to_owned(),
                    ],
                )
                .with_status_check(CheckCommand::new(
                    headless_cli,
                    vec!["auth".to_owned(), "status".to_owned()],
                ))
                .with_login_fix_hint("run `claude login` then check again")
                .with_capabilities(
                    ProviderCapabilities::none()
                        .with_mcp(true)
                        .with_load(true)
                        .with_compaction_signal(true)
                        .with_limit_dialect(LimitDialect::Claude)
                        .with_skills_dir(Some(".claude/skills"))
                        .with_env_deny(Some(EnvDenyStyle::ClaudeSessionSettings))
                        .with_extra_dirs(true)
                        .with_steering(true),
                )
                .with_mode_config(CLAUDE_MODE_CONFIG)
                .with_model_config(ModelConfigStyle::Passthrough)
                .with_effort_config(CLAUDE_EFFORT_CONFIG)
                .with_setup(CLAUDE_SETUP)
                .with_fallback_models(claude_fallback_models()?),
        )
    }
}

/// ACP `configOptions` id of Claude's session-wide reasoning effort select.
pub(crate) const CLAUDE_EFFORT_CONFIG: &str = "effort";

/// Stable short model ids and the `effort` select values from ACP `configOptions` recordings
/// (no live CLI).
fn claude_fallback_models() -> Result<Vec<ModelCatalogEntry>, DomainError> {
    let efforts = ["low", "medium", "high", "xhigh", "max"]
        .into_iter()
        .map(ReasoningEffort::new)
        .collect::<Result<Vec<_>, _>>()?;
    ["default", "opus", "sonnet", "haiku", "fable"]
        .into_iter()
        .map(|id| {
            Ok(ModelCatalogEntry::new(ModelId::new(id)?).with_reasoning_efforts(efforts.clone()))
        })
        .collect()
}

/// Locates `claude-agent-acp` without spawning Claude itself.
#[must_use]
pub fn resolve_claude_acp_binary() -> Option<PathBuf> {
    if let Some(path) = resolve_env_override(OVERRIDE_ENV) {
        return Some(path);
    }
    if let Some(path) = find_on_path(BINARY_NAME) {
        return Some(path);
    }
    let local = PathBuf::from("node_modules").join(".bin").join(BINARY_NAME);
    local.is_file().then_some(local)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kas_domain::{ModelId, PermissionMode};

    #[test]
    fn maps_permission_modes() {
        assert_eq!(CLAUDE_MODE_CONFIG.value(PermissionMode::Manual), "default");
        assert_eq!(
            CLAUDE_MODE_CONFIG.value(PermissionMode::AcceptEdits),
            "acceptEdits"
        );
        assert_eq!(CLAUDE_MODE_CONFIG.value(PermissionMode::Auto), "auto");
    }

    #[test]
    fn maps_model_id() {
        let model = ModelId::new("haiku").expect("model");
        assert_eq!(ModelConfigStyle::Passthrough.value(&model), "haiku");
    }

    #[test]
    fn profile_capabilities_match_recordings() {
        let profile = ProviderProfile::claude().expect("claude");
        profile.assert_mcp_load_capabilities();
        assert_eq!(profile.skills_dir(), Some(".claude/skills"));
        assert_eq!(
            profile.capabilities().env_deny(),
            Some(EnvDenyStyle::ClaudeSessionSettings)
        );
        assert!(profile.capabilities().extra_dirs());
    }
}
