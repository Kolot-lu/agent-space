//! Worktree `.env*` deny files and git `info/exclude`.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::ports::{EnvDenyStyle, EnvGuardFiles, EnvGuardOutcome};
use kas_runtime::FsEnvGuardFiles;
use kas_runtime::testing::{git_out, init_git_repo, run_in};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::{TempDir, tempdir};

const CLAUDE_REL: &str = ".claude/settings.local.json";
const CURSOR_REL: &str = ".cursorignore";

struct WorktreeFx {
    _root: TempDir,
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

async fn apply(worktree: &Path, style: EnvDenyStyle) -> EnvGuardOutcome {
    FsEnvGuardFiles::new()
        .apply(worktree, style)
        .await
        .expect("apply")
}

fn porcelain_empty(worktree: &Path) {
    assert_eq!(
        git_out(worktree, &["status", "--porcelain"]),
        "",
        "worktree should stay clean"
    );
}

#[tokio::test]
async fn claude_creates_settings_and_hides_them_from_git() {
    let fx = worktree_fx();
    assert_eq!(
        apply(&fx.worktree, EnvDenyStyle::ClaudeSettings).await,
        EnvGuardOutcome::Written
    );
    let value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(fx.worktree.join(CLAUDE_REL)).expect("settings"))
            .expect("json");
    let deny = value["permissions"]["deny"].as_array().expect("deny");
    for rule in [
        "Read(./.env)",
        "Read(./.env.*)",
        "Read(**/.env)",
        "Read(**/.env.*)",
    ] {
        assert!(
            deny.iter().any(|item| item.as_str() == Some(rule)),
            "{rule}"
        );
    }
    assert!(
        exclude_text(&fx.worktree)
            .lines()
            .any(|line| line == CLAUDE_REL)
    );
    porcelain_empty(&fx.worktree);
}

#[tokio::test]
async fn claude_keeps_existing_keys_and_is_idempotent() {
    let fx = worktree_fx();
    fs::create_dir_all(fx.worktree.join(".claude")).expect("dir");
    fs::write(
        fx.worktree.join(CLAUDE_REL),
        r#"{"permissions":{"allow":["Read(./src)"]},"model":"keep"}"#,
    )
    .expect("write");
    assert_eq!(
        apply(&fx.worktree, EnvDenyStyle::ClaudeSettings).await,
        EnvGuardOutcome::Written
    );
    let text = fs::read_to_string(fx.worktree.join(CLAUDE_REL)).expect("settings");
    let value: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(value["model"], "keep");
    assert_eq!(value["permissions"]["allow"][0], "Read(./src)");
    assert_eq!(
        apply(&fx.worktree, EnvDenyStyle::ClaudeSettings).await,
        EnvGuardOutcome::AlreadyPresent
    );
    assert_eq!(
        fs::read_to_string(fx.worktree.join(CLAUDE_REL)).expect("again"),
        text
    );
}

#[tokio::test]
async fn claude_skips_tracked_settings() {
    let fx = worktree_fx();
    fs::create_dir_all(fx.worktree.join(".claude")).expect("dir");
    let original = "{\"keep\":true}\n";
    fs::write(fx.worktree.join(CLAUDE_REL), original).expect("write");
    run_in(&fx.worktree, &["git", "add", "-f", CLAUDE_REL]);
    run_in(&fx.worktree, &["git", "commit", "-m", "settings"]);
    assert_eq!(
        apply(&fx.worktree, EnvDenyStyle::ClaudeSettings).await,
        EnvGuardOutcome::SkippedTracked {
            file: PathBuf::from(CLAUDE_REL)
        }
    );
    assert_eq!(
        fs::read_to_string(fx.worktree.join(CLAUDE_REL)).expect("settings"),
        original
    );
}

#[tokio::test]
async fn cursor_creates_ignore_and_hides_it_from_git() {
    let fx = worktree_fx();
    assert_eq!(
        apply(&fx.worktree, EnvDenyStyle::CursorIgnore).await,
        EnvGuardOutcome::Written
    );
    let text = fs::read_to_string(fx.worktree.join(CURSOR_REL)).expect("ignore");
    assert!(text.lines().any(|line| line == ".env"));
    assert!(text.lines().any(|line| line == ".env.*"));
    assert!(
        exclude_text(&fx.worktree)
            .lines()
            .any(|line| line == CURSOR_REL)
    );
    porcelain_empty(&fx.worktree);
}

#[tokio::test]
async fn cursor_appends_missing_lines_once() {
    let fx = worktree_fx();
    fs::write(fx.worktree.join(CURSOR_REL), "secret.txt\n.env\n").expect("write");
    assert_eq!(
        apply(&fx.worktree, EnvDenyStyle::CursorIgnore).await,
        EnvGuardOutcome::Written
    );
    let text = fs::read_to_string(fx.worktree.join(CURSOR_REL)).expect("ignore");
    assert!(text.contains("secret.txt"));
    assert!(text.lines().any(|line| line == ".env.*"));
    assert_eq!(
        apply(&fx.worktree, EnvDenyStyle::CursorIgnore).await,
        EnvGuardOutcome::AlreadyPresent
    );
    assert_eq!(
        fs::read_to_string(fx.worktree.join(CURSOR_REL)).expect("again"),
        text
    );
}

#[tokio::test]
async fn cursor_skips_tracked_ignore() {
    let fx = worktree_fx();
    fs::write(fx.worktree.join(CURSOR_REL), "keep-me\n").expect("write");
    run_in(&fx.worktree, &["git", "add", CURSOR_REL]);
    run_in(&fx.worktree, &["git", "commit", "-m", "ignore"]);
    assert_eq!(
        apply(&fx.worktree, EnvDenyStyle::CursorIgnore).await,
        EnvGuardOutcome::SkippedTracked {
            file: PathBuf::from(CURSOR_REL)
        }
    );
    assert_eq!(
        fs::read_to_string(fx.worktree.join(CURSOR_REL)).expect("ignore"),
        "keep-me\n"
    );
}

#[tokio::test]
async fn invalid_claude_json_is_left_alone() {
    let fx = worktree_fx();
    fs::create_dir_all(fx.worktree.join(".claude")).expect("dir");
    fs::write(fx.worktree.join(CLAUDE_REL), "{not json").expect("write");
    let err = FsEnvGuardFiles::new()
        .apply(&fx.worktree, EnvDenyStyle::ClaudeSettings)
        .await
        .expect_err("invalid");
    assert!(matches!(err, kas_app::AppError::Validation(_)));
    assert_eq!(
        fs::read_to_string(fx.worktree.join(CLAUDE_REL)).expect("settings"),
        "{not json"
    );
}
