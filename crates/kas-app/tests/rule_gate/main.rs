//! [`RuleGate`] on fakes: owned paths, tests, and per-rule reporting.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod checkouts;
mod once;
mod support;

use kas_app::ports::CompletionGate;
use support::{assert_pass, details, enforce, fx, inplace, run_tests, task_with, unassigned};

#[tokio::test]
async fn no_daemon_rules_pass() {
    let fx = fx().await;
    let task = task_with(&fx, &["crates/kas-app/"]).await;
    fx.workspace
        .set_changed_paths(fx.worktree.clone(), vec!["secret.rs".into()]);
    let failures = fx.gate.check(&task).await.expect("check");
    assert_pass(&failures);
}

#[tokio::test]
async fn owned_paths_accept_glob_folder_and_exact_entries() {
    let fx = fx().await;
    enforce(&fx, "Stay in owned paths", &["owned_paths_only"]).await;
    let task = task_with(&fx, &["*.md", "crates/kas-app/", "README.md"]).await;
    fx.workspace.set_changed_paths(
        fx.worktree.clone(),
        vec![
            "notes.md".into(),
            "crates/kas-app/src/lib.rs".into(),
            "README.md".into(),
        ],
    );
    let failures = fx.gate.check(&task).await.expect("check");
    assert_pass(&failures);
}

#[tokio::test]
async fn owned_paths_fail_lists_five_then_plus_n_more() {
    let fx = fx().await;
    enforce(&fx, "Stay in owned paths", &["owned_paths_only"]).await;
    let task = task_with(&fx, &["src/lib.rs"]).await;
    fx.workspace.set_changed_paths(
        fx.worktree.clone(),
        vec![
            "src/lib.rs".into(),
            "a.rs".into(),
            "b.rs".into(),
            "c.rs".into(),
            "d.rs".into(),
            "e.rs".into(),
            "f.rs".into(),
            "g.rs".into(),
        ],
    );
    let failures = fx.gate.check(&task).await.expect("check");
    assert_eq!(
        details(&failures),
        vec!["Stay in owned paths (owned_paths_only) a.rs, b.rs, c.rs, d.rs, e.rs +2 more"]
    );
}

#[tokio::test]
async fn no_spec_files_or_in_place_agent_pass_owned_paths() {
    let mut fx = fx().await;
    enforce(&fx, "Stay in owned paths", &["owned_paths_only"]).await;
    let empty = task_with(&fx, &[]).await;
    fx.workspace
        .set_changed_paths(fx.worktree.clone(), vec!["outside.rs".into()]);
    assert_pass(&fx.gate.check(&empty).await.expect("empty"));
    inplace(&mut fx).await;
    let scoped = task_with(&fx, &["src/lib.rs"]).await;
    assert_pass(&fx.gate.check(&scoped).await.expect("inplace"));
}

#[tokio::test]
async fn tests_pass_none_failed_and_later_success() {
    let fx = fx().await;
    enforce(&fx, "Tests must pass", &["tests_pass"]).await;
    let task = task_with(&fx, &[]).await;
    let none = fx.gate.check(&task).await.expect("none");
    assert_eq!(
        details(&none),
        vec!["Tests must pass (tests_pass) no test run through run_command since the task started"]
    );
    run_tests(&fx, &["cargo", "test"], 1).await;
    fx.clock.advance(std::time::Duration::from_secs(1));
    let failed = fx.gate.check(&task).await.expect("failed");
    assert_eq!(
        details(&failed),
        vec!["Tests must pass (tests_pass) last test run exited with 1"]
    );
    fx.clock.advance(std::time::Duration::from_secs(1));
    run_tests(&fx, &["cargo", "nextest", "run"], 0).await;
    assert_pass(&fx.gate.check(&task).await.expect("passed"));
}

#[tokio::test]
async fn tests_pass_ignores_a_run_from_before_the_task_started() {
    let fx = fx().await;
    enforce(&fx, "Tests must pass", &["tests_pass"]).await;
    run_tests(&fx, &["cargo", "xtask", "ci"], 0).await;
    fx.clock.advance(std::time::Duration::from_secs(5));
    let task = task_with(&fx, &[]).await;
    let failures = fx.gate.check(&task).await.expect("check");
    assert_eq!(
        details(&failures),
        vec!["Tests must pass (tests_pass) no test run through run_command since the task started"]
    );
}

#[tokio::test]
async fn tests_pass_without_assignee_passes() {
    let fx = fx().await;
    enforce(&fx, "Tests must pass", &["tests_pass"]).await;
    let task = unassigned(&fx).await;
    assert_pass(&fx.gate.check(&task).await.expect("check"));
}

#[tokio::test]
async fn one_rule_with_two_failing_checks_reports_two_lines() {
    let fx = fx().await;
    enforce(&fx, "Ship clean", &["owned_paths_only", "tests_pass"]).await;
    let task = task_with(&fx, &["src/lib.rs"]).await;
    fx.workspace
        .set_changed_paths(fx.worktree.clone(), vec!["other.rs".into()]);
    let failures = fx.gate.check(&task).await.expect("check");
    assert_eq!(
        details(&failures),
        vec![
            "Ship clean (owned_paths_only) other.rs",
            "Ship clean (tests_pass) no test run through run_command since the task started",
        ]
    );
}
