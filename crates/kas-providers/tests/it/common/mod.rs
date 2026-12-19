//! Shared helpers for kas-providers integration tests.
#![allow(dead_code)] // not every submodule uses every helper
#![allow(clippy::expect_used, clippy::unwrap_used)]

pub(crate) mod sanitize;

use kas_app::ProviderHealth;
use kas_providers::LIVE_PROVIDER_CHECK_ENV;
use std::path::{Path, PathBuf};

/// Writes a stub that prints `version` when invoked with `--version`.
///
/// On Windows the stub is a `.cmd` file (`CreateProcess` cannot run shebang scripts).
/// On Unix it is a `#!/bin/sh` script with mode `0o755`.
pub(crate) fn write_version_stub(dir: &Path, name: &str, version: &str) -> PathBuf {
    #[cfg(windows)]
    {
        let stub = dir.join(format!("{name}.cmd"));
        let content = format!(
            "@echo off\r\nif \"%1\"==\"--version\" (\r\n  echo {version}\r\n  exit /b 0\r\n)\r\nexit /b 1\r\n"
        );
        std::fs::write(&stub, content).expect("write stub");
        stub
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        let stub = dir.join(name);
        let content = format!(
            "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo {version}; exit 0; fi\nexit 1\n"
        );
        std::fs::write(&stub, content).expect("write stub");
        let mut perms = std::fs::metadata(&stub).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&stub, perms).unwrap();
        stub
    }
}

/// CI / unit tests must leave live provider checks disabled.
pub(crate) fn assert_live_check_env_unset() {
    assert!(
        std::env::var(LIVE_PROVIDER_CHECK_ENV).is_err(),
        "tests must not set {LIVE_PROVIDER_CHECK_ENV}"
    );
}

/// Asserts doctor health for an installed stub with skipped live login.
///
/// Live check off → `logged_in: None` and no user-facing `KAS_` env hints.
pub(crate) fn assert_skipped_login_health(health: &ProviderHealth, expected_version: &str) {
    assert!(health.installed, "stub binary should count as installed");
    assert_eq!(health.version.as_deref(), Some(expected_version));
    assert_eq!(health.logged_in, None);
    assert!(
        health
            .problems
            .iter()
            .all(|problem| !problem.contains("KAS_")),
        "problems must not mention env vars, got {:?}",
        health.problems
    );
    assert!(
        health
            .fix_hint
            .as_ref()
            .is_none_or(|hint| !hint.contains("KAS_")),
        "fix_hint must not mention env vars, got {:?}",
        health.fix_hint
    );
}
