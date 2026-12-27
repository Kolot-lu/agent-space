//! Shared helpers for kas-providers integration tests.
#![allow(dead_code)] // not every submodule uses every helper
#![allow(clippy::expect_used, clippy::unwrap_used)]

pub(crate) mod sanitize;

use kas_app::{ProcessSpawner, ProviderHealth};
use kas_providers::{AcpConnector, LIVE_PROVIDER_CHECK_ENV, ProviderClis};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The real runtime spawner (process groups, tree kill), as the daemon wires it. It ends the
/// test process if a test reaches a CLI installed on this machine.
pub(crate) fn spawner() -> Arc<dyn ProcessSpawner> {
    let none = ProviderClis::Isolated(std::env::temp_dir().join("no-provider-clis"));
    none.guard(Arc::new(kas_runtime::ProcessTreeSpawner::new()))
}

/// [`AcpConnector`] over `registry` with the real spawner.
pub(crate) fn connector(registry: kas_providers::ProviderRegistry) -> AcpConnector {
    AcpConnector::new(registry.with_spawner(spawner()))
}

/// The `fake` connector (built `fake-acp-agent`) with the real spawner.
pub(crate) fn fake_connector() -> AcpConnector {
    AcpConnector::fake(env!("CARGO_BIN_EXE_fake-acp-agent"))
        .expect("fake connector")
        .with_spawner(spawner())
}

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

/// Whether `pid` is alive (`ps -p` lists it). Unix only.
#[cfg(unix)]
pub(crate) fn pid_alive(pid: u32) -> bool {
    let listed = std::process::Command::new("ps")
        .arg("-o")
        .arg("stat=")
        .arg("-p")
        .arg(pid.to_string())
        .output();
    // A zombie (`Z`) has exited; it only waits for its parent to reap it.
    listed.is_ok_and(|out| {
        out.status.success()
            && !String::from_utf8_lossy(&out.stdout)
                .trim_start()
                .starts_with('Z')
    })
}

/// Polls until `pid` is gone (an orphan is reaped by init shortly after it dies). Unix only.
#[cfg(unix)]
pub(crate) async fn assert_gone(pid: u32, within: std::time::Duration) {
    let deadline = tokio::time::Instant::now() + within;
    while pid_alive(pid) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "process {pid} still alive"
        );
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

/// Reads the sleeper pid the fake agent wrote (see `FAKE_ACP_SLEEPER_PID_FILE`).
#[cfg(unix)]
pub(crate) async fn read_sleeper_pid(path: &Path) -> u32 {
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        if let Ok(text) = std::fs::read_to_string(path)
            && let Ok(pid) = text.trim().parse()
        {
            return pid;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "fake agent wrote no sleeper pid"
        );
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
}
