//! `opencode` provider profile: launches `opencode acp`.
//!
//! # Binary resolution
//!
//! 1. `KAS_OPENCODE` — absolute path override (tests / custom installs).
//! 2. `opencode` on `PATH`.
//!
//! Doctor: `opencode auth list` / fix hint `opencode auth login`.
//! Permissions: ACP `mode` is always `build`; KAS modes map onto `OPENCODE_CONFIG_CONTENT`
//! (`permission` map, with `.env*` reads denied). Official ACP docs: `ask` →
//! `session/request_permission`.

mod setup;

pub(crate) use setup::OPENCODE_SETUP;

use crate::catalog::ModelCatalogEntry;
use crate::limits::LimitDialect;
use crate::profile::{ModeConfigMap, ModelConfigStyle, ProviderCapabilities, ProviderProfile};
use crate::profiles::acp_cli::{AcpCliProfileParts, build_acp_cli_profile};
use crate::profiles::path_util::resolve_override_or_path;
use kas_app::EnvDenyStyle;
use kas_domain::{DomainError, ModelId, PermissionMode};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub(crate) const BINARY_NAME: &str = "opencode";
pub(crate) const OVERRIDE_ENV: &str = "KAS_OPENCODE";

/// ACP agent id is always `build` (not `plan` — that denies edits).
pub(crate) const OPENCODE_MODE_CONFIG: ModeConfigMap = ModeConfigMap {
    manual: "build",
    accept_edits: "build",
    auto: "build",
};

const OPENCODE_PERMISSION_MODES: &[PermissionMode] = &[
    PermissionMode::Manual,
    PermissionMode::AcceptEdits,
    PermissionMode::Auto,
];

impl ProviderProfile {
    /// Built-in `opencode` ACP profile (`opencode acp`).
    ///
    /// # Errors
    /// Returns [`DomainError`] if the `opencode` provider id fails validation (it should not).
    pub fn opencode() -> Result<Self, DomainError> {
        let binary = resolve_opencode_binary().unwrap_or_else(|| PathBuf::from(BINARY_NAME));
        Ok(build_acp_cli_profile(AcpCliProfileParts {
            provider_id: "opencode",
            binary,
            status_args: vec!["auth".to_owned(), "list".to_owned()],
            login_fix_hint: "run `opencode auth login` then check again",
            capabilities: ProviderCapabilities::none()
                .with_mcp(true)
                .with_load(true)
                .with_extra_dirs(true)
                .with_limit_dialect(LimitDialect::Generic)
                .with_env_deny(Some(EnvDenyStyle::OpenCodeConfig))
                .with_permission_modes(Some(OPENCODE_PERMISSION_MODES)),
            modes: OPENCODE_MODE_CONFIG,
            models: ModelConfigStyle::Passthrough,
            setup: OPENCODE_SETUP,
            fallback_models: opencode_fallback_models()?,
        })?
        .with_permission_env(opencode_permission_env))
    }
}

/// Maps KAS permission mode onto `OPENCODE_CONFIG_CONTENT` (does not touch user config files).
///
/// Uses the documented v1 `permission` map. `"*"` covers every tool; a later more-specific
/// key (e.g. `edit`) overrides `"*"` because opencode converts the map to ordered rules and
/// takes `findLast` match. The `read` map comes last and denies `.env*` files (examples stay
/// readable), so even `Auto` cannot read them.
pub(crate) fn opencode_permission_env(mode: PermissionMode) -> BTreeMap<String, String> {
    let content = match mode {
        PermissionMode::Manual => {
            r#"{"permission":{"*":"ask","read":{"*":"ask","*.env":"deny","*.env.*":"deny","*.env.example":"allow"}}}"#
        }
        PermissionMode::AcceptEdits => {
            r#"{"permission":{"*":"ask","edit":"allow","read":{"*":"ask","*.env":"deny","*.env.*":"deny","*.env.example":"allow"}}}"#
        }
        PermissionMode::Auto => {
            r#"{"permission":{"*":"allow","read":{"*":"allow","*.env":"deny","*.env.*":"deny","*.env.example":"allow"}}}"#
        }
    };
    BTreeMap::from([("OPENCODE_CONFIG_CONTENT".to_owned(), content.to_owned())])
}

fn opencode_fallback_models() -> Result<Vec<ModelCatalogEntry>, DomainError> {
    Ok(vec![
        ModelCatalogEntry::new(ModelId::new("opencode/big-pickle")?),
        ModelCatalogEntry::new(ModelId::new("opencode-go/claude-haiku-5-5")?),
        ModelCatalogEntry::new(ModelId::new("opencode/nemotron-3.5-lightning-free")?),
    ])
}

/// Locates `opencode` without spawning a session.
#[must_use]
pub fn resolve_opencode_binary() -> Option<PathBuf> {
    resolve_override_or_path(OVERRIDE_ENV, BINARY_NAME)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_always_build_and_permission_env_maps() {
        assert_eq!(OPENCODE_MODE_CONFIG.value(PermissionMode::Manual), "build");
        assert_eq!(
            OPENCODE_MODE_CONFIG.value(PermissionMode::AcceptEdits),
            "build"
        );
        assert_eq!(OPENCODE_MODE_CONFIG.value(PermissionMode::Auto), "build");
        for (mode, base) in [
            (PermissionMode::Manual, r#""*":"ask""#),
            (PermissionMode::AcceptEdits, r#""*":"ask","edit":"allow""#),
            (PermissionMode::Auto, r#""*":"allow""#),
        ] {
            let env = opencode_permission_env(mode);
            let content = env.get("OPENCODE_CONFIG_CONTENT").expect("content");
            let value: serde_json::Value = serde_json::from_str(content).expect("json");
            assert!(content.starts_with(&format!(r#"{{"permission":{{{base},"read":"#)));
            let read = &value["permission"]["read"];
            assert_eq!(read["*.env"], "deny");
            assert_eq!(read["*.env.*"], "deny");
            assert_eq!(read["*.env.example"], "allow");
        }
    }

    #[test]
    fn profile_carries_acp_and_setup_data() {
        let profile = ProviderProfile::opencode().expect("opencode");
        assert_eq!(profile.args(), &["acp".to_owned()]);
        profile.assert_mcp_load_capabilities();
        assert!(profile.capabilities().extra_dirs());
        assert_eq!(profile.mode_config(), Some(OPENCODE_MODE_CONFIG));
        assert!(profile.supports_permission_mode(PermissionMode::Manual));
        assert!(
            !profile
                .permission_launch_env(PermissionMode::Auto)
                .is_empty()
        );
    }
}
