//! Small builders and assertions shared by the forge tests.

use super::super::ProjectScope;
use super::super::{TaskCommand, TaskStatus, seed_coord, seed_worktree_worker, task_in_review};
use super::support::ForgeFx;
use kas_app::{BranchReview, ProjectScope as Scope};
use kas_domain::{
    ForgeConnection, ForgeKind, ForgeLink, ForgeLinkKind, ForgeOptions, ForgeSettings, PrState,
    Task,
};
use url::Url;

pub(super) fn review_of(branch: &str) -> BranchReview {
    BranchReview {
        files: Vec::new(),
        conflicts: Vec::new(),
        uncommitted_files: 0,
        commits_ahead: 1,
        target: "main".into(),
        branch: branch.into(),
    }
}

/// A task in Review assigned to a worktree worker.
pub(super) async fn review_task(fx: &ForgeFx) -> Task {
    let _coord = seed_coord(&fx.fx).await;
    let worker = seed_worktree_worker(&fx.fx).await;
    task_in_review(&fx.fx, Some(worker.id())).await
}

pub(super) async fn approve(fx: &ForgeFx, task: &Task) -> kas_app::ApproveOutcome {
    fx.fx
        .workspace
        .push_branch_review(Ok(review_of("kas/x/worker")));
    fx.fx
        .review
        .approve(Scope::Owner, task.id())
        .await
        .expect("approve")
}

pub(super) async fn status(fx: &ForgeFx, task: &Task) -> TaskStatus {
    fx.fx
        .tasks
        .get(ProjectScope::Owner, task.id())
        .await
        .expect("task")
        .status()
        .clone()
}

pub(super) async fn all_links(fx: &ForgeFx) -> Vec<ForgeLink> {
    use kas_app::ForgeLinkRepo;
    fx.links.list_project(fx.fx.project).await.expect("links")
}

pub(super) async fn links_of(fx: &ForgeFx, pick: fn(&ForgeLinkKind) -> bool) -> Vec<ForgeLink> {
    all_links(fx)
        .await
        .into_iter()
        .filter(|link| pick(link.kind()))
        .collect()
}

pub(super) fn is_pr(kind: &ForgeLinkKind) -> bool {
    matches!(kind, ForgeLinkKind::PullRequest { .. })
}

pub(super) fn is_thread(kind: &ForgeLinkKind) -> bool {
    matches!(kind, ForgeLinkKind::Thread { .. })
}

pub(super) fn is_ci(kind: &ForgeLinkKind) -> bool {
    matches!(kind, ForgeLinkKind::CiFailure { .. })
}

pub(super) fn is_issue(kind: &ForgeLinkKind) -> bool {
    matches!(kind, ForgeLinkKind::Issue)
}

/// Every task of the project except `skip`.
pub(super) async fn other_tasks(fx: &ForgeFx, skip: Option<&Task>) -> Vec<Task> {
    fx.fx
        .deps
        .tasks
        .list_by_project(fx.fx.project)
        .await
        .expect("tasks")
        .into_iter()
        .filter(|task| skip.is_none_or(|item| item.id() != task.id()))
        .collect()
}

/// Texts of every message sent in the project.
pub(super) async fn notes(fx: &ForgeFx) -> Vec<String> {
    fx.fx
        .deps
        .messages
        .list_by_project(fx.fx.project, 100)
        .await
        .expect("messages")
        .into_iter()
        .map(|message| format!("{message:?}"))
        .collect()
}

/// Moves a task from Todo through Review (no assignee needed).
pub(super) async fn finish_task(fx: &ForgeFx, task: &Task) {
    for command in [TaskCommand::Start, TaskCommand::SubmitForReview] {
        fx.fx
            .tasks
            .apply(ProjectScope::Owner, task.id(), command)
            .await
            .expect("apply");
    }
}

/// Assigns `fix` like its original and moves it into Review, ready to approve.
pub(super) async fn submit_fix(fx: &ForgeFx, fix: &Task, original: &Task) {
    let scope = ProjectScope::Owner;
    fx.fx
        .tasks
        .assign(scope, fix.id(), original.assignee())
        .await
        .expect("assign");
    for command in [TaskCommand::Start, TaskCommand::SubmitForReview] {
        fx.fx
            .tasks
            .apply(scope, fix.id(), command)
            .await
            .expect("apply");
    }
}

/// A task in Review that approve turned into pull request #8.
pub(super) async fn approved(fx: &ForgeFx) -> Task {
    let task = review_task(fx).await;
    approve(fx, &task).await;
    task
}

/// Seeds the coordinator and runs one cycle that imports the labelled issue.
pub(super) async fn import_issue(fx: &ForgeFx) {
    let _coord = seed_coord(&fx.fx).await;
    fx.svc.sync_now(fx.fx.project).await.expect("import");
}

/// Asserts that some coordinator note contains `needle`.
pub(super) async fn assert_noted(fx: &ForgeFx, needle: &str) {
    let all = notes(fx).await;
    assert!(
        all.iter().any(|note| note.contains(needle)),
        "no note with {needle:?} in {all:?}"
    );
}

/// The forge side of pull request #8 changes state (a human merged or closed it).
pub(super) fn set_pr_state(fx: &ForgeFx, state: PrState, merged: bool) {
    let mut pr = fx.forge.pr(8).expect("pr");
    pr.state = state;
    pr.merged = merged;
    fx.forge.set_pr(pr);
}

/// Settings that keep the stored connection and use `label` for issue import.
pub(super) async fn settings_with(fx: &ForgeFx, label: Option<&str>) -> ForgeSettings {
    let current = fx.svc.settings(fx.fx.project).await.expect("settings");
    let token = current.connection().expect("connection").token();
    let conn = ForgeConnection::new(
        ForgeKind::GitHub,
        Url::parse("https://api.github.com").expect("url"),
        token,
    )
    .expect("connection");
    ForgeSettings::from_parts(Some(conn), Vec::new(), label, ForgeOptions::default())
        .expect("settings")
}
