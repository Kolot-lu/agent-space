//! Shared helpers for runtime integration tests (feature `testing`).

#![allow(
    clippy::expect_used,
    clippy::missing_panics_doc,
    clippy::panic,
    clippy::unwrap_used
)]

use std::fs;
use std::path::Path;
use std::process::Command;

/// Initializes a tiny git repo with one commit on `main`.
pub fn init_git_repo(path: &Path) {
    init_unborn_git_repo(path);
    std::fs::write(path.join("README.md"), "hello\n").expect("write README");
    run(path, &["git", "add", "README.md"]);
    run(path, &["git", "commit", "-m", "init"]);
}

/// Initializes a git repo with an unborn `main` branch (no commits).
pub fn init_unborn_git_repo(path: &Path) {
    std::fs::create_dir_all(path).expect("mkdir");
    run(path, &["git", "init", "-b", "main"]);
    run(path, &["git", "config", "user.email", "test@example.com"]);
    run(path, &["git", "config", "user.name", "Test"]);
}

/// Runs `args[0]` with the remaining args in `cwd`.
pub fn run_in(cwd: &Path, args: &[&str]) {
    run(cwd, args);
}

/// Writes `body` under `dir/rel`, creating parents as needed.
#[allow(dead_code)]
pub fn write_file(dir: &Path, rel: &str, body: &str) {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("mkdir");
    }
    fs::write(path, body).expect("write");
}

/// Runs `git` in `cwd` and returns trimmed stdout (panics on failure).
#[must_use]
pub fn git_out(cwd: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn run(cwd: &Path, args: &[&str]) {
    let status = Command::new(args[0])
        .args(&args[1..])
        .current_dir(cwd)
        .status()
        .unwrap_or_else(|err| panic!("spawn {}: {err}", args[0]));
    assert!(status.success(), "{args:?} failed with {status}");
}
