//! Review threads and failed CI become fix tasks on the pull-request branch.

use super::support::{
    ForgeFx, all_links, approve, approved, assert_noted, forge_fx, is_ci, is_thread, links_of,
    other_tasks, review_of, review_task, status, submit_fix,
};
use kas_app::ports::{ForgeCi, ForgeThread};
use kas_app::testing::{sample_ci, sample_thread};
use kas_app::{ApproveOutcome, ProjectScope};
use kas_domain::{MAX_FIX_TASKS_PER_PR, PrState, Task, TaskStatus};

/// The seeded labelled issue would import as an extra task; these tests count fix tasks only.
async fn fixes_fx() -> super::support::ForgeFx {
    let fx = forge_fx().await;
    fx.forge.remove_issue(7);
    fx
}

fn thread(id: &str, body: &str) -> ForgeThread {
    sample_thread(id, false, body)
}

fn failing(sha: &str) -> (String, ForgeCi) {
    (sha.into(), sample_ci())
}

/// The original task is approved and one open thread became a fix task.
async fn thread_fix(fx: &ForgeFx, body: &str) -> (Task, Task) {
    let original = review_task(fx).await;
    approve(fx, &original).await;
    fx.forge.set_threads(8, vec![thread("t1", body)]);
    fx.svc.sync_now(fx.fx.project).await.expect("sync");
    let fix = other_tasks(fx, Some(&original)).await.remove(0);
    (original, fix)
}

#[tokio::test]
async fn thread_becomes_a_fix_task_that_pushes_and_resolves_on_approve() {
    let fx = fixes_fx().await;
    let (original, fix) = thread_fix(&fx, "please rename this\nit is unclear").await;
    assert_eq!(fix.title().as_str(), "Fix: please rename this");
    assert_eq!(*fix.status(), TaskStatus::Todo);
    assert_eq!(fix.depends_on(), []);
    assert_eq!(fix.role(), original.role());
    let spec = &fix.spec().description;
    assert!(spec.contains("> please rename this\n> it is unclear"));
    assert!(spec.contains("src/lib.rs:4"));
    assert!(spec.contains("https://forge.example/acme/widget/pull/8"));
    assert!(spec.contains("`kas/x/worker`"), "names the PR branch");
    assert_eq!(links_of(&fx, is_thread).await.len(), 1);
    // The fix is approved on the PR branch: push, no new PR, reply + resolve, task done.
    submit_fix(&fx, &fix, &original).await;
    let outcome = approve(&fx, &fix).await;
    assert!(
        matches!(outcome, ApproveOutcome::Done { .. }),
        "got {outcome:?}"
    );
    assert_eq!(
        fx.fx.workspace.push_calls().len(),
        2,
        "one push per approve"
    );
    assert_eq!(fx.forge.count("create_pr"), 1, "no second pull request");
    assert_eq!(fx.forge.resolved(), vec!["t1".to_owned()]);
    assert_eq!(status(&fx, &fix).await, TaskStatus::Done);
    assert_eq!(links_of(&fx, is_thread).await[0].state(), PrState::Closed);
    // Approving the original again must push the fix, not the commit it was handed in with.
    let tasks = &fx.fx.tasks;
    let commit = |id| async move {
        let task = tasks.get(ProjectScope::Owner, id).await.expect("task");
        task.hand_ins()[0].commit.clone()
    };
    assert_eq!(commit(original.id()).await, commit(fix.id()).await);
}

#[tokio::test]
async fn fix_task_on_another_branch_is_refused() {
    let fx = fixes_fx().await;
    let (original, fix) = thread_fix(&fx, "rename").await;
    submit_fix(&fx, &fix, &original).await;
    fx.fx
        .workspace
        .push_branch_review(Ok(review_of("kas/other")));
    let err = fx
        .fx
        .review
        .approve(ProjectScope::Owner, fix.id())
        .await
        .expect_err("wrong branch");
    assert!(err.to_string().contains("kas/x/worker"));
    assert_eq!(fx.fx.workspace.push_calls().len(), 1);
}

#[tokio::test]
async fn ci_failure_makes_one_fix_task_per_head() {
    let fx = fixes_fx().await;
    let original = approved(&fx).await;
    fx.forge.set_log(
        "job-1",
        "step 1 ok\nerror: assertion failed in unit\nstep 3",
    );
    let (sha, ci) = failing("def456");
    fx.forge.set_ci(sha, ci);
    fx.svc.sync_now(fx.fx.project).await.expect("sync");
    fx.svc.sync_now(fx.fx.project).await.expect("sync again");
    let fixes = other_tasks(&fx, Some(&original)).await;
    assert_eq!(fixes.len(), 1, "one fix task for this head");
    assert_eq!(fixes[0].title().as_str(), "Fix CI: unit");
    let spec = &fixes[0].spec().description;
    assert!(spec.contains("https://forge.example/checks/1"));
    assert!(spec.contains("> "), "log is quoted");
    assert!(spec.contains("assertion failed in unit"));
    // A new head failing again gets its own task; the old one stays open.
    let mut pr = fx.forge.pr(8).expect("pr");
    pr.head_sha = "new789".into();
    fx.forge.set_pr(pr);
    let (sha, ci) = failing("new789");
    fx.forge.set_ci(sha, ci);
    fx.svc.sync_now(fx.fx.project).await.expect("new head");
    assert_eq!(other_tasks(&fx, Some(&original)).await.len(), 2);
    assert_eq!(links_of(&fx, is_ci).await.len(), 2);
}

#[tokio::test]
async fn fix_tasks_are_capped_per_pull_request() {
    let fx = fixes_fx().await;
    let original = approved(&fx).await;
    let many: Vec<ForgeThread> = (0..MAX_FIX_TASKS_PER_PR + 3)
        .map(|index| thread(&format!("t{index}"), &format!("comment {index}")))
        .collect();
    fx.forge.set_threads(8, many);
    fx.svc.sync_now(fx.fx.project).await.expect("sync");
    fx.svc.sync_now(fx.fx.project).await.expect("sync again");
    let created = other_tasks(&fx, Some(&original)).await.len();
    assert_eq!(created, MAX_FIX_TASKS_PER_PR as usize);
    let cap_notes = super::support::notes(&fx)
        .await
        .into_iter()
        .filter(|note| note.contains("reached the limit"))
        .count();
    assert_eq!(cap_notes, 1, "one note, not one per cycle");
    assert_eq!(all_links(&fx).await.len(), created + 1);
}

#[tokio::test]
async fn thread_resolved_on_the_forge_notes_the_open_fix_task_without_cancelling() {
    let fx = fixes_fx().await;
    let (_, fix) = thread_fix(&fx, "rename").await;
    fx.forge
        .set_threads(8, vec![sample_thread("t1", true, "rename")]);
    fx.svc.sync_now(fx.fx.project).await.expect("sync");
    assert_eq!(*fix.status(), TaskStatus::Todo, "not cancelled");
    assert_eq!(links_of(&fx, is_thread).await[0].state(), PrState::Closed);
    assert_noted(&fx, "was resolved on the forge").await;
}
