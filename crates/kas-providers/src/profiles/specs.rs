//! Lookup table from provider id → setup / mode data defined in profile modules.
//!
//! Adding a provider: define `*_SETUP` in `profiles/<name>/setup.rs` (and mode/model maps
//! in `mod.rs`), then add one arm here. Do not put auth/health match arms in `setup/**`
//! or `registry/**`.

use super::{claude, cursor, opencode};
use crate::profile::ProviderSetupSpec;

/// Looks up setup data by provider id (the single name table for setup adapters).
#[must_use]
pub(crate) fn setup_spec_for(provider: &str) -> Option<&'static ProviderSetupSpec> {
    match provider {
        "claude" => Some(&claude::CLAUDE_SETUP),
        "cursor" => Some(&cursor::CURSOR_SETUP),
        "opencode" => Some(&opencode::OPENCODE_SETUP),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::LaunchEnvKind;
    use kas_domain::PermissionMode;

    #[test]
    fn setup_spec_table_covers_builtins_without_caller_name_match() {
        let claude = setup_spec_for("claude").expect("claude");
        assert_eq!(claude.detect_cli, "claude");
        assert!(matches!(
            claude.launch,
            LaunchEnvKind::CliPathEnv {
                cli_path_env: "CLAUDE_CODE_EXECUTABLE",
                api_key_env: Some("ANTHROPIC_API_KEY"),
            }
        ));
        assert!(claude.health_check.is_some());
        let cursor = setup_spec_for("cursor").expect("cursor");
        assert_eq!(cursor.detect_cli, "cursor-agent");
        assert_eq!(cursor.status_argv, &["status", "--format", "json"]);
        let opencode = setup_spec_for("opencode").expect("opencode");
        assert_eq!(opencode.detect_cli, "opencode");
        assert_eq!(opencode.status_argv, &["auth", "list"]);
        assert!(opencode.health_check.is_some());
        assert!(setup_spec_for("codex").is_none());
    }

    #[test]
    fn auth_parse_fns_differ_per_profile_and_drive_behaviour() {
        let open = setup_spec_for("opencode").expect("opencode");
        let claude = setup_spec_for("claude").expect("claude");
        assert_ne!(open.status_argv, claude.status_argv);
        assert_ne!(open.auth_parse as usize, claude.auth_parse as usize);
        let signed_in = (open.auth_parse)("└  1 credentials\n").expect("parse");
        assert!(signed_in.logged_in);
        let claude_in = (claude.auth_parse)(r#"{"loggedIn": true, "email": "a@b.c"}"#).expect("c");
        assert!(claude_in.logged_in);
        assert_eq!(claude_in.email.as_deref(), Some("a@b.c"));
        assert_eq!(
            opencode::OPENCODE_MODE_CONFIG.value(PermissionMode::Manual),
            "build"
        );
        assert_eq!(
            claude::CLAUDE_MODE_CONFIG.value(PermissionMode::Manual),
            "default"
        );
    }
}
