//! Owned-paths gate walks every assignee checkout.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "../support/two_repos.rs"]
mod two_repos;

use super::support::{assert_pass, details, enforce, fx, task_with};
use kas_app::ports::CompletionGate;
use kas_domain::test_support::abs_path;
use kas_domain::{AgentWorkspace, RepoCheckout};
use std::path::PathBuf;
use two_repos::attach_backend_and_frontend;

#[tokio::test]
async fn owned_paths_flags_change_in_second_checkout() {
    let fx = fx().await;
    let front_wt = abs_path("rule-gate-front-wt");
    attach_front_and_checkout(&fx, front_wt.clone()).await;
    enforce(&fx, "Stay in owned paths", &["owned_paths_only"]).await;
    let task = task_with(&fx, &["backend:src/lib.rs"]).await;
    fx.workspace
        .set_changed_paths(front_wt, vec!["src/app.ts".into()]);
    let failures = fx.gate.check(&task).await.expect("check");
    assert_eq!(
        details(&failures),
        vec!["Stay in owned paths (owned_paths_only) frontend:src/app.ts"]
    );
}

#[tokio::test]
async fn owned_paths_pass_when_second_checkout_stays_in_files() {
    let fx = fx().await;
    let front_wt = abs_path("rule-gate-front-ok");
    attach_front_and_checkout(&fx, front_wt.clone()).await;
    enforce(&fx, "Stay in owned paths", &["owned_paths_only"]).await;
    let task = task_with(&fx, &["frontend:src/**"]).await;
    fx.workspace
        .set_changed_paths(front_wt, vec!["src/app.ts".into()]);
    assert_pass(&fx.gate.check(&task).await.expect("check"));
}

async fn attach_front_and_checkout(fx: &super::support::Fx, front_wt: PathBuf) {
    let (backend, front_id) =
        attach_backend_and_frontend(&fx.deps, fx.project, "rule-gate-front-repo", "develop").await;
    let mut agent = fx
        .deps
        .agents
        .get(fx.worker)
        .await
        .expect("agent")
        .expect("missing");
    agent.set_workspace(AgentWorkspace::Worktree {
        cwd: fx.worktree.clone(),
        repo: backend,
        others: vec![RepoCheckout {
            repo: front_id,
            path: front_wt,
        }],
        read_only: Vec::new(),
    });
    fx.deps.agents.save(&agent).await.expect("save");
}
