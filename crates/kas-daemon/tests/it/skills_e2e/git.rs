//! Git exclude helpers for the skills daemon E2E.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::process::Command;

pub(super) fn exclude_path(cwd: &Path) -> PathBuf {
    let out = Command::new("git")
        .args(["rev-parse", "--git-path", "info/exclude"])
        .current_dir(cwd)
        .output()
        .expect("git-path");
    assert!(out.status.success(), "git rev-parse --git-path");
    let text = String::from_utf8_lossy(&out.stdout);
    let path = PathBuf::from(text.trim());
    if path.is_absolute() {
        path
    } else {
        cwd.join(path)
    }
}

pub(super) fn exclude_count(path: &Path, line: &str) -> usize {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|item| item.trim() == line)
        .count()
}
