//! `.env` files in a backend subfolder, as a plain folder and as its own git repository.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_index::detect_repo;
use std::fs;
use std::path::{Path, PathBuf};

mod detect_support;
use detect_support::{temp_dir, write};

const BACKEND: &str = "api-backend";

/// Key shapes of a typical backend `.env`: numbers, words, sizes, durations, ratios, blank lines.
const DEFAULT_ENV: &str = "PORT=3000\n\nNODE_ENV=development\n\nMAX_HEAP=1024m\n\n\
REQUEST_TIMEOUT=30s\n\nSAMPLE_RATE=1.0\n\nDB_PASSWORD=placeholder-a\n";
const LOCAL_ENV: &str = "PORT=3001\n\nDB_PASSWORD=placeholder-b\n\nCACHE_TTL=30s\n";

/// Removes the temp folder when the test ends, also when an assertion fails.
struct Cleanup(PathBuf);

impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn git_repo(root: &Path) {
    write(&root.join(".git/HEAD"), "ref: refs/heads/main\n");
    fs::create_dir_all(root.join(".git/refs/heads")).expect("refs");
}

/// A repo with the backend subfolder holding four env-like files and a `.gitignore` for them.
fn layout(label: &str) -> PathBuf {
    let root = temp_dir(label);
    git_repo(&root);
    write(&root.join(".gitignore"), ".env\n.env.*\n!.env.example\n");
    let backend = root.join(BACKEND);
    write(&backend.join(".gitignore"), ".env\n.env.local\n");
    write(&backend.join(".env"), DEFAULT_ENV);
    write(&backend.join(".env.local"), LOCAL_ENV);
    write(&backend.join("env.test"), "TEST_ONLY=placeholder-c\n");
    write(&backend.join(".env.example"), "PORT=\nNODE_ENV=\n");
    root
}

fn env_rows(root: &Path) -> Vec<(String, String, bool, Vec<String>, usize)> {
    detect_repo(root)
        .expect("detect")
        .env_files
        .into_iter()
        .map(|file| {
            (
                file.path.to_string_lossy().replace('\\', "/"),
                file.env,
                file.example,
                file.keys,
                file.skipped_lines,
            )
        })
        .collect()
}

fn keys(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn expected(prefix: &str) -> Vec<(String, String, bool, Vec<String>, usize)> {
    let default = keys(&[
        "DB_PASSWORD",
        "MAX_HEAP",
        "NODE_ENV",
        "PORT",
        "REQUEST_TIMEOUT",
        "SAMPLE_RATE",
    ]);
    vec![
        (format!("{prefix}.env"), "default".into(), false, default, 0),
        (
            format!("{prefix}.env.example"),
            "default".into(),
            true,
            keys(&["NODE_ENV", "PORT"]),
            0,
        ),
        (
            format!("{prefix}.env.local"),
            "local".into(),
            false,
            keys(&["CACHE_TTL", "DB_PASSWORD", "PORT"]),
            0,
        ),
    ]
}

#[test]
fn gitignored_env_files_in_a_backend_subfolder_are_found_with_every_key() {
    let root = layout("subfolder");
    let _cleanup = Cleanup(root.clone());
    assert_eq!(env_rows(&root), expected(&format!("{BACKEND}/")));
}

#[test]
fn backend_subfolder_that_is_its_own_repo_is_found_from_both_roots() {
    let root = layout("own-repo");
    let _cleanup = Cleanup(root.clone());
    let backend = root.join(BACKEND);
    git_repo(&backend);
    assert_eq!(env_rows(&backend), expected(""));
    assert_eq!(env_rows(&root), expected(&format!("{BACKEND}/")));
}

#[test]
fn five_service_repos_under_one_folder_each_report_their_own_env_files() {
    let parent = temp_dir("five-services");
    let _cleanup = Cleanup(parent.clone());
    let services = ["api", "web", "worker", "auth", "billing"];
    for name in services {
        let root = parent.join(name);
        git_repo(&root);
        write(&root.join(".env"), DEFAULT_ENV);
        write(&root.join(".env.local"), LOCAL_ENV);
    }
    for name in services {
        let rows = env_rows(&parent.join(name));
        let paths: Vec<_> = rows.iter().map(|row| row.0.as_str()).collect();
        assert_eq!(paths, [".env", ".env.local"], "{name}");
    }
    // The parent folder, a repo or not, still sees every service file under its folder.
    for parent_is_repo in [false, true] {
        if parent_is_repo {
            git_repo(&parent);
        }
        assert_eq!(env_rows(&parent).len(), 10);
    }
}
