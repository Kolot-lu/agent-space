//! Git exclude helpers for the skills daemon E2E.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};

pub(super) fn exclude_path(cwd: &Path) -> PathBuf {
    let git = cwd.join(".git");
    if git.is_dir() {
        return git.join("info").join("exclude");
    }
    let text = fs::read_to_string(&git).expect("git file");
    let gitdir = text
        .lines()
        .find_map(|line| line.strip_prefix("gitdir:"))
        .map(str::trim)
        .expect("gitdir");
    let gitdir = Path::new(gitdir);
    let gitdir = if gitdir.is_absolute() {
        gitdir.to_path_buf()
    } else {
        cwd.join(gitdir)
    };
    gitdir.join("info").join("exclude")
}

pub(super) fn exclude_count(path: &Path, line: &str) -> usize {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|item| item.trim() == line)
        .count()
}
