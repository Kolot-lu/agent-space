//! Same daemon check on two rules is evaluated once.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::support::{details, enforce, fx, task_with};
use kas_app::ports::CompletionGate;

#[tokio::test]
async fn two_rules_on_the_same_check_evaluate_once() {
    let fx = fx().await;
    enforce(&fx, "Paths A", &["owned_paths_only"]).await;
    enforce(&fx, "Paths B", &["owned_paths_only"]).await;
    let task = task_with(&fx, &["src/lib.rs"]).await;
    fx.workspace
        .set_changed_paths(fx.worktree.clone(), vec!["outside.rs".into()]);
    let before = fx.workspace.changed_path_calls();
    let failures = fx.gate.check(&task).await.expect("check");
    assert_eq!(fx.workspace.changed_path_calls() - before, 1);
    let mut lines = details(&failures);
    lines.sort();
    assert_eq!(
        lines,
        vec![
            "Paths A (owned_paths_only) outside.rs",
            "Paths B (owned_paths_only) outside.rs",
        ]
    );
}
