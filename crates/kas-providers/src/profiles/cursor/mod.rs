//! Cursor provider profile: launches `cursor-agent acp`.
//!
//! # Binary resolution
//!
//! 1. `KAS_CURSOR_AGENT` — absolute path override (tests / custom installs).
//! 2. `cursor-agent` on `PATH` (preferred over bare `agent`, which may be another tool).
//!
//! Headless fallback (profile data): `cursor-agent -p --trust --output-format stream-json <prompt>`.
//! Doctor: `cursor-agent status --format json` / fix hint `cursor-agent login`.
//!
//! # Session config (`session/set_config_option`)
//!
//! After `session/new`, the connector applies profile [`ModeConfigMap`] /
//! [`ModelConfigStyle`] data (`CURSOR_MODE_CONFIG` / `CURSOR_MODEL_CONFIG`).
//!
//! Cursor modes: `agent` / `plan` / `ask`. Model values often need brackets
//! (e.g. `default[]`).

mod setup;

pub(crate) use setup::CURSOR_SETUP;

use crate::catalog::ModelCatalogEntry;
use crate::limits::LimitDialect;
use crate::profile::{ModeConfigMap, ModelConfigStyle, ProviderCapabilities, ProviderProfile};
use crate::profiles::acp_cli::{AcpCliProfileParts, build_acp_cli_profile};
use crate::profiles::path_util::resolve_override_or_path;
use kas_app::EnvDenyStyle;
use kas_domain::{DomainError, ModelId, ReasoningEffort};
use std::path::PathBuf;

pub(crate) const BINARY_NAME: &str = "cursor-agent";
pub(crate) const OVERRIDE_ENV: &str = "KAS_CURSOR_AGENT";

/// ACP mode ids from Cursor `session/new` recordings.
pub(crate) const CURSOR_MODE_CONFIG: ModeConfigMap = ModeConfigMap {
    manual: "ask",
    accept_edits: "agent",
    auto: "agent",
};

/// Cursor ACP model style: empty / `auto` / `default` → `default[]`.
pub(crate) const CURSOR_MODEL_CONFIG: ModelConfigStyle = ModelConfigStyle::NormalizeDefault {
    default_value: "default[]",
};

impl ProviderProfile {
    /// Built-in Cursor ACP profile (`cursor-agent acp`).
    ///
    /// # Errors
    /// Returns [`DomainError`] if the `cursor` provider id fails validation (it should not).
    pub fn cursor() -> Result<Self, DomainError> {
        let binary = resolve_cursor_agent_binary().unwrap_or_else(|| PathBuf::from(BINARY_NAME));
        // Capabilities observed for Cursor ACP: MCP + session/load work; terminal/create unused;
        // mid-turn steering not wired.
        Ok(build_acp_cli_profile(AcpCliProfileParts {
            provider_id: "cursor",
            binary,
            status_args: vec![
                "status".to_owned(),
                "--format".to_owned(),
                "json".to_owned(),
            ],
            login_fix_hint: "run `cursor-agent login` then check again",
            capabilities: ProviderCapabilities::none()
                .with_mcp(true)
                .with_load(true)
                .with_limit_dialect(LimitDialect::Cursor)
                .with_env_deny(Some(EnvDenyStyle::CursorCliConfig))
                .with_announced_mcp_calls(true)
                // `cursor-agent acp` refuses `session/new` in a folder it does not trust, and
                // `acp` takes no options of its own.
                .with_trusts_workspace(true),
            modes: CURSOR_MODE_CONFIG,
            models: CURSOR_MODEL_CONFIG,
            setup: CURSOR_SETUP,
            fallback_models: cursor_fallback_models()?,
        })?
        .with_headless(None, cursor_headless_args()))
    }
}

/// Small static list; full catalogs come from recorded `session/new` discovery.
fn cursor_fallback_models() -> Result<Vec<ModelCatalogEntry>, DomainError> {
    Ok(vec![
        ModelCatalogEntry::new(ModelId::new("default[]")?),
        ModelCatalogEntry::new(ModelId::new("composer-2.5[fast=true]")?),
        ModelCatalogEntry::new(ModelId::new(
            "claude-opus-5-5[context=300k,effort=medium,fast=false]",
        )?)
        .with_reasoning_efforts(vec![ReasoningEffort::new("medium")?]),
    ])
}

/// Default headless argv for `cursor-agent` (`-p` stream-json).
#[must_use]
pub(crate) fn cursor_headless_args() -> Vec<String> {
    vec![
        "-p".to_owned(),
        "--trust".to_owned(),
        "--output-format".to_owned(),
        "stream-json".to_owned(),
    ]
}

/// Locates `cursor-agent` without spawning a session.
#[must_use]
pub fn resolve_cursor_agent_binary() -> Option<PathBuf> {
    resolve_override_or_path(OVERRIDE_ENV, BINARY_NAME)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kas_domain::PermissionMode;

    #[test]
    fn maps_permission_modes() {
        assert_eq!(CURSOR_MODE_CONFIG.value(PermissionMode::Manual), "ask");
        assert_eq!(
            CURSOR_MODE_CONFIG.value(PermissionMode::AcceptEdits),
            "agent"
        );
        assert_eq!(CURSOR_MODE_CONFIG.value(PermissionMode::Auto), "agent");
    }

    #[test]
    fn maps_model_id() {
        let model = ModelId::new("default").expect("model");
        assert_eq!(CURSOR_MODEL_CONFIG.value(&model), "default[]");
        let explicit = ModelId::new("default[]").expect("model");
        assert_eq!(CURSOR_MODEL_CONFIG.value(&explicit), "default[]");
    }

    #[test]
    fn profile_carries_acp_and_headless_data() {
        let profile = ProviderProfile::cursor().expect("cursor");
        assert_eq!(profile.provider().as_str(), "cursor");
        assert_eq!(profile.args(), &["acp".to_owned()]);
        assert!(profile.capabilities().trusts_workspace());
        assert!(!profile.capabilities().extra_dirs());
        assert!(profile.acp_available());
        assert!(!profile.uses_headless());
        assert_eq!(profile.headless_args(), cursor_headless_args().as_slice());
        let check = profile.status_check().expect("status check");
        assert_eq!(
            check.args(),
            &[
                "status".to_owned(),
                "--format".to_owned(),
                "json".to_owned()
            ]
        );
        profile.assert_mcp_load_capabilities();
        assert_eq!(profile.skills_dir(), None);
        assert_eq!(
            profile.capabilities().env_deny(),
            Some(kas_app::EnvDenyStyle::CursorCliConfig)
        );
    }
}
