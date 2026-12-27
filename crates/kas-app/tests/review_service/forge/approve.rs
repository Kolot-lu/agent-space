//! Approve opens or updates pull requests; PR mode wins over the merge queue.

use super::support::{
    approve, approved, assert_noted, forge_fx, forge_on, is_pr, links_of, review_of, review_task,
    status,
};
use kas_app::ports::PushOutcome;
use kas_app::{ApproveOutcome, BranchReview, ForgeLinkRepo, ProjectScope};
use kas_domain::{ForgeOption, ForgeOptions, PrState, TaskStatus};

#[tokio::test]
async fn approve_pushes_and_opens_a_pull_request_and_the_task_stays_in_review() {
    let fx = forge_fx().await;
    let task = review_task(&fx).await;
    let outcome = approve(&fx, &task).await;
    let ApproveOutcome::PullRequests { prs, merged } = outcome else {
        panic!("expected pull requests, got {outcome:?}");
    };
    assert_eq!(merged, []);
    assert_eq!(prs.len(), 1);
    assert_eq!(prs[0].number, 8);
    assert_eq!(prs[0].repo_name, "app");
    assert_eq!(status(&fx, &task).await, TaskStatus::Review);
    let pushes = fx.fx.workspace.push_calls();
    assert_eq!(pushes.len(), 1);
    assert_eq!(pushes[0].branch, "kas/x/worker");
    assert_eq!(pushes[0].remote, "https://github.com/acme/app.git");
    assert_eq!(pushes[0].username.as_deref(), Some("x-access-token"));
    let created = fx.forge.created();
    assert_eq!(created.len(), 1);
    assert_eq!(created[0].title, "Ship feature");
    assert_eq!(
        (created[0].head.as_str(), created[0].base.as_str()),
        ("kas/x/worker", "main")
    );
    let links = links_of(&fx, is_pr).await;
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].state(), PrState::Open);
}

#[tokio::test]
async fn re_approve_pushes_without_a_new_pull_request() {
    let fx = forge_fx().await;
    let task = approved(&fx).await;
    let outcome = approve(&fx, &task).await;
    assert!(matches!(outcome, ApproveOutcome::PullRequests { .. }));
    assert_eq!(fx.fx.workspace.push_calls().len(), 2);
    assert_eq!(fx.forge.count("create_pr"), 1);
    assert_eq!(links_of(&fx, is_pr).await.len(), 1);
}

#[tokio::test]
async fn rejected_push_blocks_the_link_and_notes_the_coordinator() {
    let fx = forge_fx().await;
    let task = approved(&fx).await;
    fx.fx.workspace.push_push_outcome(Ok(PushOutcome::Rejected {
        reason: "non-fast-forward".into(),
    }));
    let outcome = approve(&fx, &task).await;
    let ApproveOutcome::Partial { reason, .. } = outcome else {
        panic!("expected a stop, got {outcome:?}");
    };
    assert!(reason.contains("non-fast-forward"));
    let link = &links_of(&fx, is_pr).await[0];
    assert!(
        link.blocked()
            .is_some_and(|text| text.contains("non-fast-forward"))
    );
    assert_eq!(status(&fx, &task).await, TaskStatus::Review);
    assert_noted(&fx, "was refused by the forge").await;
}

#[tokio::test]
async fn first_push_rejected_opens_no_pull_request() {
    let fx = forge_fx().await;
    let task = review_task(&fx).await;
    fx.fx.workspace.push_push_outcome(Ok(PushOutcome::Rejected {
        reason: "protected branch".into(),
    }));
    let outcome = approve(&fx, &task).await;
    assert!(matches!(outcome, ApproveOutcome::Partial { .. }));
    assert_eq!(fx.forge.count("create_pr"), 0);
    assert_eq!(links_of(&fx, is_pr).await, []);
    assert_eq!(status(&fx, &task).await, TaskStatus::Review);
}

#[tokio::test]
async fn pr_mode_beats_the_merge_queue() {
    use super::super::merge_queue::support::{armed, queued_task};
    let queue = armed().await;
    let task = queued_task(&queue).await;
    let fx = forge_on(queue.review_fx, ForgeOptions::default(), None, true).await;
    fx.fx
        .workspace
        .push_branch_review(Ok(review_of("kas/x/worker")));
    let outcome = fx
        .fx
        .review
        .approve(kas_app::ProjectScope::Owner, task.id())
        .await
        .expect("approve");
    assert!(
        matches!(outcome, ApproveOutcome::PullRequests { .. }),
        "got {outcome:?}"
    );
    let queued = queue.queue.list(fx.fx.project).await.expect("queue");
    assert_eq!(queued, []);
}

#[tokio::test]
async fn unmapped_repo_keeps_the_local_path() {
    let fx = forge_on(
        super::super::fixture().await,
        ForgeOptions::default(),
        None,
        false,
    )
    .await;
    let task = review_task(&fx).await;
    fx.fx
        .workspace
        .push_merge_outcome(Ok(kas_app::MergeOutcome::Merged {
            commit: "abc1234".into(),
        }));
    let outcome = approve(&fx, &task).await;
    assert!(
        matches!(outcome, ApproveOutcome::Done { .. }),
        "got {outcome:?}"
    );
    assert_eq!(fx.fx.workspace.push_calls(), []);
    assert_eq!(status(&fx, &task).await, TaskStatus::Done);
    let links = fx.links.list_task(task.id()).await.expect("links");
    assert_eq!(links, []);
}

#[tokio::test]
async fn pr_on_approve_off_keeps_the_local_path() {
    let options = ForgeOptions::default().with(ForgeOption::PrOnApprove, false);
    let fx = forge_on(super::super::fixture().await, options, None, true).await;
    let task = review_task(&fx).await;
    fx.fx
        .workspace
        .push_merge_outcome(Ok(kas_app::MergeOutcome::NothingToMerge));
    let outcome = approve(&fx, &task).await;
    assert!(matches!(outcome, ApproveOutcome::Done { .. }));
    assert_eq!(fx.forge.count("create_pr"), 0);
}

#[tokio::test]
async fn the_pull_request_gets_the_handed_in_commit() {
    let fx = forge_fx().await;
    let task = approved(&fx).await;
    let point = task.hand_ins()[0].commit.clone();
    assert_eq!(fx.fx.workspace.used_hand_ins(), [point]);
}

#[tokio::test]
async fn nothing_left_to_publish_closes_the_task() {
    let fx = forge_fx().await;
    let task = review_task(&fx).await;
    fx.fx.workspace.push_branch_review(Ok(BranchReview {
        commits_ahead: 0,
        ..review_of("kas/x/worker")
    }));

    let outcome = fx
        .fx
        .review
        .approve(ProjectScope::Owner, task.id())
        .await
        .expect("approve");

    assert!(
        matches!(outcome, ApproveOutcome::Done { .. }),
        "{outcome:?}"
    );
    assert_eq!(status(&fx, &task).await, TaskStatus::Done);
    assert_eq!(fx.fx.workspace.push_calls().len(), 0);
    assert_eq!(fx.forge.count("create_pr"), 0);
}
