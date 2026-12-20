//! [`IndexRepoDetector`] matches [`detect_repo`] on a fixture repo.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::ports::RepoDetector;
use kas_index::{IndexRepoDetector, detect_repo};
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/detect")
        .join(name)
}

#[test]
fn adapter_matches_detect_repo_on_stack_fixture() {
    let root = fixture("stack");
    let expected = detect_repo(&root).expect("detect");
    let actual = IndexRepoDetector.detect(&root).expect("adapter");
    assert_eq!(actual, expected);
}

#[test]
fn adapter_findings_json_keeps_env_keys_without_values() {
    let root = std::env::temp_dir().join(format!("kas-detect-adapter-env-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("temp");
    std::fs::write(
        root.join(".env"),
        "API_TOKEN=adapter-secret-value-must-not-leak\n",
    )
    .expect("env");
    let findings = IndexRepoDetector.detect(&root).expect("adapter");
    let json = serde_json::to_string(&findings).expect("json");
    assert!(json.contains("API_TOKEN"));
    assert!(!json.contains("adapter-secret-value-must-not-leak"));
    let _ = std::fs::remove_dir_all(&root);
}
