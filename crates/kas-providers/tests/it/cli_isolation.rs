//! An isolated run cannot start an installed CLI: the attempt ends the test process.

#![allow(clippy::expect_used)]

use crate::common::spawner;
use kas_app::ProcessSpec;

/// Set in the child run of this test, which makes the forbidden start.
const CHILD: &str = "KAS_TEST_REACH_INSTALLED";

#[tokio::test]
async fn reaching_an_installed_cli_fails_the_test() {
    if std::env::var_os(CHILD).is_some() {
        // A bare name is searched on PATH. No such program exists, so nothing can start.
        let spec = ProcessSpec::new("kas-no-such-provider-cli", std::env::temp_dir());
        let _ = spawner().spawn(spec).await;
        return;
    }
    let output = std::process::Command::new(std::env::current_exe().expect("test binary"))
        .args([
            "--exact",
            "cli_isolation::reaching_an_installed_cli_fails_the_test",
        ])
        .arg("--nocapture")
        .env(CHILD, "1")
        .output()
        .expect("run the child test");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    assert!(
        stderr.contains("refusing to start the installed CLI"),
        "{stderr}"
    );
}
