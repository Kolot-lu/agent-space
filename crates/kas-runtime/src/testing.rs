//! Shared helpers for runtime integration tests (feature `testing`).

#![allow(
    clippy::expect_used,
    clippy::missing_panics_doc,
    clippy::panic,
    clippy::unwrap_used
)]

use std::path::Path;
use std::process::Command;

/// Initializes a tiny git repo with one commit on `main`.
pub fn init_git_repo(path: &Path) {
    run(path, &["git", "init", "-b", "main"]);
    run(path, &["git", "config", "user.email", "test@example.com"]);
    run(path, &["git", "config", "user.name", "Test"]);
    std::fs::write(path.join("README.md"), "hello\n").expect("write README");
    run(path, &["git", "add", "README.md"]);
    run(path, &["git", "commit", "-m", "init"]);
}

fn run(cwd: &Path, args: &[&str]) {
    let status = Command::new(args[0])
        .args(&args[1..])
        .current_dir(cwd)
        .status()
        .unwrap_or_else(|err| panic!("spawn {}: {err}", args[0]));
    assert!(status.success(), "{args:?} failed with {status}");
}
