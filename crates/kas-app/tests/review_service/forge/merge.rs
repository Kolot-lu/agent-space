//! Merge when ready; refusals block without a retry storm; human merges and closes.

use super::support::{
    all_links, approve, approved, assert_noted, forge_fx, forge_on, import_issue, is_pr, links_of,
    other_tasks, set_pr_state, status,
};
use kas_app::ports::{ForgeCi, MergeResult};
use kas_domain::{CiState, ForgeOption, ForgeOptions, PrState, TaskStatus};

fn green(sha: &str, fx: &super::support::ForgeFx) {
    fx.forge.set_ci(
        sha,
        ForgeCi {
            state: CiState::Success,
            checks: Vec::new(),
        },
    );
}

/// An approved pull request whose CI is green.
async fn green_pr() -> (super::support::ForgeFx, kas_domain::Task) {
    let fx = forge_fx().await;
    let task = approved(&fx).await;
    green("def456", &fx);
    (fx, task)
}

#[tokio::test]
async fn ready_pull_request_is_merged_and_the_task_becomes_done() {
    let fx = forge_fx().await;
    let task = approved(&fx).await;
    fx.svc.sync_now(fx.fx.project).await.expect("pending ci");
    assert_eq!(fx.forge.count("merge_pr"), 0, "CI is not green yet");
    assert_eq!(status(&fx, &task).await, TaskStatus::Review);
    green("def456", &fx);
    fx.svc.sync_now(fx.fx.project).await.expect("merge");
    assert_eq!(fx.forge.count("merge_pr"), 1);
    assert_eq!(status(&fx, &task).await, TaskStatus::Done);
    assert_eq!(links_of(&fx, is_pr).await[0].state(), PrState::Merged);
    assert!(
        fx.forge
            .calls()
            .contains(&"delete_branch:kas/x/worker".to_owned())
    );
    assert!(
        !fx.fx.workspace.synced().is_empty(),
        "agent checkout synced"
    );
}

#[tokio::test]
async fn branch_is_kept_when_the_option_is_off() {
    let options = ForgeOptions::default().with(ForgeOption::DeleteBranchAfterMerge, false);
    let fx = forge_on(super::super::fixture().await, options, None, true).await;
    let task = approved(&fx).await;
    green("def456", &fx);
    fx.svc.sync_now(fx.fx.project).await.expect("merge");
    assert_eq!(status(&fx, &task).await, TaskStatus::Done);
    assert_eq!(fx.forge.count("delete_branch"), 0);
}

#[tokio::test]
async fn merge_does_not_wait_for_ci_when_not_required() {
    let options = ForgeOptions::default().with(ForgeOption::RequireCiGreen, false);
    let fx = forge_on(super::super::fixture().await, options, None, true).await;
    let task = approved(&fx).await;
    fx.svc.sync_now(fx.fx.project).await.expect("merge");
    assert_eq!(status(&fx, &task).await, TaskStatus::Done);
}

#[tokio::test]
async fn open_fix_task_or_thread_blocks_the_merge() {
    let fx = forge_fx().await;
    fx.forge.remove_issue(7);
    let task = approved(&fx).await;
    green("def456", &fx);
    fx.forge.set_threads(
        8,
        vec![kas_app::ports::ForgeThread {
            id: "t1".into(),
            resolved: false,
            path: None,
            line: None,
            body: "hold on".into(),
            author: "octo-user".into(),
            url: "https://forge.example/thread/t1".into(),
        }],
    );
    fx.svc.sync_now(fx.fx.project).await.expect("sync");
    assert_eq!(fx.forge.count("merge_pr"), 0, "fix task is open");
    assert_eq!(other_tasks(&fx, Some(&task)).await.len(), 1);
}

#[tokio::test]
async fn not_mergeable_blocks_the_link_without_a_retry_storm() {
    let (fx, task) = green_pr().await;
    fx.forge.set_merge(MergeResult::NotMergeable {
        reason: "review required".into(),
    });
    fx.svc.sync_now(fx.fx.project).await.expect("first");
    assert_eq!(fx.forge.count("merge_pr"), 1);
    assert_eq!(
        links_of(&fx, is_pr).await[0].blocked(),
        Some("review required")
    );
    fx.svc.sync_now(fx.fx.project).await.expect("second");
    assert_eq!(fx.forge.count("merge_pr"), 2, "one attempt per cycle");
    assert_eq!(status(&fx, &task).await, TaskStatus::Review);
    // The block clears once the forge allows the merge.
    fx.forge.set_merge(MergeResult::Merged { sha: "m1".into() });
    fx.svc.sync_now(fx.fx.project).await.expect("third");
    assert_eq!(status(&fx, &task).await, TaskStatus::Done);
    assert_eq!(links_of(&fx, is_pr).await[0].blocked(), None);
}

#[tokio::test]
async fn head_changed_waits_for_the_next_cycle() {
    let (fx, task) = green_pr().await;
    fx.forge.set_merge(MergeResult::HeadChanged);
    fx.svc.sync_now(fx.fx.project).await.expect("sync");
    assert_eq!(status(&fx, &task).await, TaskStatus::Review);
    assert_eq!(links_of(&fx, is_pr).await[0].blocked(), None);
}

#[tokio::test]
async fn human_merge_is_picked_up() {
    let fx = forge_fx().await;
    let task = approved(&fx).await;
    set_pr_state(&fx, PrState::Merged, true);
    fx.svc.sync_now(fx.fx.project).await.expect("sync");
    assert_eq!(status(&fx, &task).await, TaskStatus::Done);
    assert_eq!(fx.forge.count("merge_pr"), 0, "KAS did not merge");
    assert_eq!(links_of(&fx, is_pr).await[0].state(), PrState::Merged);
}

#[tokio::test]
async fn human_close_notes_the_coordinator_and_keeps_the_task_in_review() {
    let fx = forge_fx().await;
    let task = approved(&fx).await;
    set_pr_state(&fx, PrState::Closed, false);
    fx.svc.sync_now(fx.fx.project).await.expect("sync");
    assert_eq!(status(&fx, &task).await, TaskStatus::Review);
    assert_eq!(all_links(&fx).await[0].state(), PrState::Closed);
    assert_noted(&fx, "was closed on the forge").await;
}

#[tokio::test]
async fn issue_linked_task_closes_the_issue_after_the_merge() {
    let fx = forge_fx().await;
    import_issue(&fx).await;
    let imported = other_tasks(&fx, None).await.remove(0);
    let worker = super::super::seed_worktree_worker(&fx.fx).await;
    fx.fx
        .tasks
        .assign(
            kas_app::ProjectScope::Owner,
            imported.id(),
            Some(worker.id()),
        )
        .await
        .expect("assign");
    super::support::finish_task(&fx, &imported).await;
    approve(&fx, &imported).await;
    assert!(fx.forge.created()[0].body.contains("Closes #7"));
    green("def456", &fx);
    fx.svc.sync_now(fx.fx.project).await.expect("merge");
    assert_eq!(status(&fx, &imported).await, TaskStatus::Done);
    assert_eq!(fx.forge.count("close_issue"), 1);
}
