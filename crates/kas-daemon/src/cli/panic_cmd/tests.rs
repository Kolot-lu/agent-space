//! Unit tests for panic CLI helpers.

use super::preview::{
    PreviewCounts, ReportCounts, confirms, format_preview_line, format_report_lines, resolve_token,
};
use std::fs;
use std::path::Path;

#[test]
fn token_prefers_flag_over_env_and_file() {
    let dir = tempfile::tempdir().expect("temp");
    write_token(dir.path(), "from-file");
    let token = resolve_token(
        Some(" from-flag ".into()),
        Some("from-env".into()),
        dir.path(),
    )
    .expect("token");
    assert_eq!(token, "from-flag");
}

#[test]
fn token_uses_env_when_flag_missing() {
    let dir = tempfile::tempdir().expect("temp");
    write_token(dir.path(), "from-file");
    let token = resolve_token(None, Some(" from-env ".into()), dir.path()).expect("token");
    assert_eq!(token, "from-env");
}

#[test]
fn token_reads_file_when_flag_and_env_missing() {
    let dir = tempfile::tempdir().expect("temp");
    write_token(dir.path(), " file-token \n");
    let token = resolve_token(None, None, dir.path()).expect("token");
    assert_eq!(token, "file-token");
}

#[test]
fn token_missing_returns_error() {
    let dir = tempfile::tempdir().expect("temp");
    let err = resolve_token(None, Some("   ".into()), dir.path()).expect_err("missing");
    assert!(err.contains("no UI token"), "{err}");
}

#[test]
fn confirm_accepts_y_yes_case_insensitive() {
    assert!(confirms("y"));
    assert!(confirms("Y"));
    assert!(confirms(" yes\n"));
    assert!(confirms("Yes"));
    assert!(!confirms("n"));
    assert!(!confirms(""));
    assert!(!confirms("yeah"));
}

#[test]
fn report_formats_counts_and_nothing() {
    let empty = format_report_lines(&ReportCounts {
        killed_commands: 0,
        cancelled_commands: 0,
        paused_agents: 0,
        failures: Vec::new(),
    });
    assert_eq!(empty, ["Nothing to stop."]);
    assert!(empty[0].to_ascii_lowercase().contains("nothing to stop"));

    let full = format_report_lines(&ReportCounts {
        killed_commands: 3,
        cancelled_commands: 2,
        paused_agents: 3,
        failures: vec!["backend: pause failed".into()],
    });
    assert_eq!(
        full[0],
        "Stopped 5 commands (2 cancelled), paused 3 agents."
    );
    assert_eq!(full[1], "Failure: backend: pause failed");
}

#[test]
fn preview_line_lists_counts() {
    let line = format_preview_line(&PreviewCounts {
        commands: 5,
        agents: 3,
    });
    assert_eq!(
        line,
        "Will stop 5 commands and pause 3 agents. Continue? [y/N]"
    );
}

fn write_token(dir: &Path, contents: &str) {
    fs::write(dir.join("ui.token"), contents).expect("write token");
}
