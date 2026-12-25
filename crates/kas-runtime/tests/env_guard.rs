//! Worktree Cursor `.env*` deny file and git `info/exclude`.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::ports::{EnvDenyStyle, EnvGuardFiles, EnvGuardOutcome};
use kas_domain::slash_path;
use kas_runtime::FsEnvGuardFiles;
use kas_runtime::testing::{git_out, init_git_repo, run_in};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::{TempDir, tempdir};

const CURSOR_REL: &str = ".cursor/cli.json";

struct WorktreeFx {
    _root: TempDir,
    /// The user's checkout the worktree was made from.
    repo: PathBuf,
    worktree: PathBuf,
}

fn worktree_fx() -> WorktreeFx {
    let root = tempdir().expect("root");
    let repo = root.path().join("repo");
    init_git_repo(&repo);
    let worktree = root.path().join("wt");
    run_in(
        &repo,
        &["git", "worktree", "add", worktree.to_str().expect("utf8")],
    );
    WorktreeFx {
        _root: root,
        repo,
        worktree,
    }
}

fn exclude_text(worktree: &Path) -> String {
    let rel = git_out(worktree, &["rev-parse", "--git-path", "info/exclude"]);
    let path = PathBuf::from(rel);
    let path = if path.is_absolute() {
        path
    } else {
        worktree.join(path)
    };
    fs::read_to_string(path).expect("exclude")
}

async fn apply(fx: &WorktreeFx, style: EnvDenyStyle) -> EnvGuardOutcome {
    FsEnvGuardFiles::new()
        .apply(&fx.worktree, style, std::slice::from_ref(&fx.repo))
        .await
        .expect("apply")
}

/// Writes `text` as the worktree's `.cursor/cli.json`.
fn plant_config(fx: &WorktreeFx, text: &str) {
    fs::create_dir_all(fx.worktree.join(".cursor")).expect("dir");
    fs::write(fx.worktree.join(CURSOR_REL), text).expect("write");
}

fn deny_rules(worktree: &Path) -> Vec<String> {
    let text = fs::read_to_string(worktree.join(CURSOR_REL)).expect("cli.json");
    let value: serde_json::Value = serde_json::from_str(&text).expect("json");
    value["permissions"]["deny"]
        .as_array()
        .expect("deny")
        .iter()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect()
}

fn porcelain_empty(worktree: &Path) {
    assert_eq!(
        git_out(worktree, &["status", "--porcelain"]),
        "",
        "worktree should stay clean"
    );
}

#[tokio::test]
async fn cursor_denies_user_checkout_env_and_hides_the_file_from_git() {
    let fx = worktree_fx();
    assert_eq!(
        apply(&fx, EnvDenyStyle::CursorCliConfig).await,
        EnvGuardOutcome::Written
    );
    let rules = deny_rules(&fx.worktree);
    let user = slash_path(&fx.repo);
    assert!(
        rules.contains(&format!("Read({user}/**/.env)")),
        "{rules:?}"
    );
    assert!(
        rules.contains(&format!("Read({user}/**/.env.*)")),
        "{rules:?}"
    );
    let own = slash_path(&fx.worktree);
    assert!(
        rules.iter().all(|rule| !rule.contains(own.as_str())
            && (rule.ends_with("/**/.env)") || rule.ends_with("/**/.env.*)"))),
        "the agent's own worktree stays readable: {rules:?}"
    );
    assert!(
        exclude_text(&fx.worktree)
            .lines()
            .any(|line| line == CURSOR_REL)
    );
    porcelain_empty(&fx.worktree);
}

#[tokio::test]
async fn cursor_keeps_existing_keys_and_is_idempotent() {
    let fx = worktree_fx();
    plant_config(
        &fx,
        r#"{"permissions":{"allow":["Shell(ls)"],"deny":["Read(secret.txt)"]},"model":"keep"}"#,
    );
    assert_eq!(
        apply(&fx, EnvDenyStyle::CursorCliConfig).await,
        EnvGuardOutcome::Written
    );
    let text = fs::read_to_string(fx.worktree.join(CURSOR_REL)).expect("cli.json");
    let value: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(value["model"], "keep");
    assert_eq!(value["permissions"]["allow"][0], "Shell(ls)");
    assert_eq!(value["permissions"]["deny"][0], "Read(secret.txt)");
    assert_eq!(
        apply(&fx, EnvDenyStyle::CursorCliConfig).await,
        EnvGuardOutcome::AlreadyPresent
    );
    assert_eq!(
        fs::read_to_string(fx.worktree.join(CURSOR_REL)).expect("again"),
        text
    );
}

#[tokio::test]
async fn cursor_skips_tracked_config() {
    let fx = worktree_fx();
    let original = "{\"keep\":true}\n";
    plant_config(&fx, original);
    run_in(&fx.worktree, &["git", "add", "-f", CURSOR_REL]);
    run_in(&fx.worktree, &["git", "commit", "-m", "config"]);
    assert_eq!(
        apply(&fx, EnvDenyStyle::CursorCliConfig).await,
        EnvGuardOutcome::SkippedTracked {
            file: PathBuf::from(CURSOR_REL)
        }
    );
    assert_eq!(
        fs::read_to_string(fx.worktree.join(CURSOR_REL)).expect("config"),
        original
    );
}

#[tokio::test]
async fn styles_without_a_file_and_empty_roots_write_nothing() {
    let fx = worktree_fx();
    for style in [
        EnvDenyStyle::ClaudeSessionSettings,
        EnvDenyStyle::OpenCodeConfig,
    ] {
        assert_eq!(apply(&fx, style).await, EnvGuardOutcome::AlreadyPresent);
    }
    let none = FsEnvGuardFiles::new()
        .apply(&fx.worktree, EnvDenyStyle::CursorCliConfig, &[])
        .await
        .expect("apply");
    assert_eq!(none, EnvGuardOutcome::AlreadyPresent);
    assert!(!fx.worktree.join(".cursor").exists());
    assert!(!fx.worktree.join(".claude").exists());
    assert!(!fx.worktree.join(".cursorignore").exists());
}

#[tokio::test]
async fn invalid_cursor_json_is_left_alone() {
    let fx = worktree_fx();
    plant_config(&fx, "{not json");
    let err = FsEnvGuardFiles::new()
        .apply(
            &fx.worktree,
            EnvDenyStyle::CursorCliConfig,
            std::slice::from_ref(&fx.repo),
        )
        .await
        .expect_err("invalid");
    assert!(matches!(err, kas_app::AppError::Validation(_)));
    assert_eq!(
        fs::read_to_string(fx.worktree.join(CURSOR_REL)).expect("config"),
        "{not json"
    );
}
