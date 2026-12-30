//! Workers started from a branch that already holds other tasks' work: only the task's own
//! changes count, and the coordinator hears of a clash once.

use super::support::{Fixture, fixture, notes, seed_worker, started_task};
use kas_app::HeldRule;
use kas_app::ProjectScope;
use kas_domain::{AgentWorkspace, HandIn, Task, TaskCommand, TaskStatus};
use std::path::PathBuf;
use time::OffsetDateTime;

const BATCH: &str = "batch-head";

/// What the batch holds: files that every worker started from it lists against `main`.
const BATCH_FILES: [&str; 3] = ["CHANGELOG.md", "CONTRIBUTING.md", "docs/guide.md"];

fn paths(own: &[&str], with_batch: bool) -> Vec<String> {
    let batch = BATCH_FILES.iter().filter(|_| with_batch);
    batch
        .copied()
        .chain(own.iter().copied())
        .map(str::to_owned)
        .collect()
}

/// A coordinator that works in a worktree standing on [`BATCH`].
async fn coordinator_on_batch(fx: &Fixture) {
    let loaded = fx
        .deps
        .projects
        .get(fx.project)
        .await
        .expect("project")
        .expect("some");
    let repo = loaded.primary_repo().expect("repo").id();
    let mut coord = fx
        .deps
        .agents
        .get(fx.coord)
        .await
        .expect("get")
        .expect("coord");
    coord.set_workspace(AgentWorkspace::Worktree {
        cwd: PathBuf::from("/wt-coord"),
        repo,
        others: Vec::new(),
        read_only: Vec::new(),
    });
    fx.deps.agents.save(&coord).await.expect("save");
    fx.workspace
        .set_head_commit(PathBuf::from("/wt-coord"), BATCH);
}

/// A worker whose worktree lists the batch and `own` against main, and only `own` against it.
async fn worker_on_batch(fx: &Fixture, name: &str, cwd: &str, own: &[&str]) -> kas_domain::Agent {
    let agent = seed_worker(fx, name, cwd).await;
    fx.workspace
        .set_changed_paths_against(PathBuf::from(cwd), "main", paths(own, true));
    fx.workspace
        .set_changed_paths_against(PathBuf::from(cwd), BATCH, paths(own, false));
    agent
}

#[tokio::test]
async fn work_the_batch_already_holds_is_not_the_workers_own() {
    let fx = fixture().await;
    coordinator_on_batch(&fx).await;
    let left = worker_on_batch(&fx, "ann", "/wt-a", &["a.rs"]).await;
    let right = worker_on_batch(&fx, "bob", "/wt-b", &["b.rs"]).await;
    started_task(&fx, "Alpha", &[], left.id()).await;
    started_task(&fx, "Beta", &[], right.id()).await;

    fx.service.check(fx.project).await.expect("check");

    assert_eq!(
        fx.service.overlaps(fx.project).await.expect("overlaps"),
        Vec::new()
    );
    assert_eq!(notes(&fx), Vec::<String>::new());
}

#[tokio::test]
async fn two_tasks_really_editing_one_file_get_one_warning_and_no_repeat() {
    let fx = fixture().await;
    coordinator_on_batch(&fx).await;
    let left = worker_on_batch(&fx, "ann", "/wt-a", &["shared.rs", "a.rs"]).await;
    let right = worker_on_batch(&fx, "bob", "/wt-b", &["shared.rs"]).await;
    started_task(&fx, "Alpha", &[], left.id()).await;
    started_task(&fx, "Beta", &[], right.id()).await;

    fx.service.check(fx.project).await.expect("check");
    fx.service.check(fx.project).await.expect("check again");

    let recorded = notes(&fx);
    assert_eq!(recorded.len(), 1, "{recorded:?}");
    assert!(
        recorded[0].contains("both touch: shared.rs"),
        "{}",
        recorded[0]
    );
    assert!(!recorded[0].contains("CHANGELOG.md"), "{}", recorded[0]);
}

#[tokio::test]
async fn many_new_pairs_arrive_in_one_message() {
    let fx = fixture().await;
    coordinator_on_batch(&fx).await;
    for (index, name) in ["ann", "bob", "cam"].into_iter().enumerate() {
        let cwd = format!("/wt-{index}");
        let agent = worker_on_batch(&fx, name, &cwd, &["shared.rs"]).await;
        started_task(&fx, &format!("Task {index}"), &[], agent.id()).await;
    }

    fx.service.check(fx.project).await.expect("check");

    let recorded = notes(&fx);
    assert_eq!(recorded.len(), 1, "{recorded:?}");
    assert!(recorded[0].starts_with("3 pairs of tasks touch the same files:"));
    assert_eq!(
        recorded[0].matches("shared.rs").count(),
        3,
        "{}",
        recorded[0]
    );
}

#[tokio::test]
async fn a_pair_that_comes_back_unchanged_is_not_announced_again() {
    let fx = fixture().await;
    coordinator_on_batch(&fx).await;
    let left = worker_on_batch(&fx, "ann", "/wt-a", &["shared.rs"]).await;
    let right = worker_on_batch(&fx, "bob", "/wt-b", &["shared.rs"]).await;
    started_task(&fx, "Alpha", &[], left.id()).await;
    started_task(&fx, "Beta", &[], right.id()).await;
    fx.service.check(fx.project).await.expect("check");

    // One git error hides the pair for a check; it is the same pair afterwards.
    fx.workspace.fail_changed_paths(PathBuf::from("/wt-b"));
    fx.service
        .check(fx.project)
        .await
        .expect("check during error");
    fx.service.check(fx.project).await.expect("check after");

    assert_eq!(notes(&fx).len(), 1);
}

#[tokio::test]
async fn a_task_in_review_whose_work_is_in_the_batch_counts_no_more() {
    let fx = fixture().await;
    coordinator_on_batch(&fx).await;
    let reviewed = worker_on_batch(&fx, "ann", "/wt-a", &["shared.rs"]).await;
    let open = worker_on_batch(&fx, "bob", "/wt-b", &["shared.rs"]).await;
    let task = started_task(&fx, "Reviewed", &[], reviewed.id()).await;
    started_task(&fx, "Open", &[], open.id()).await;
    let task = in_review_with_hand_in(&fx, task).await;
    assert_eq!(*task.status(), TaskStatus::Review);

    // Still its own work while the batch lacks it.
    assert_eq!(
        fx.service
            .overlaps(fx.project)
            .await
            .expect("overlaps")
            .len(),
        1
    );

    fx.workspace.hold_in_target("c0ffee", HeldRule::Twins);
    assert_eq!(
        fx.service.overlaps(fx.project).await.expect("overlaps"),
        Vec::new()
    );
}

async fn in_review_with_hand_in(fx: &Fixture, task: Task) -> Task {
    let mut task = fx
        .tasks
        .apply(ProjectScope::Owner, task.id(), TaskCommand::SubmitForReview)
        .await
        .expect("review");
    let loaded = fx
        .deps
        .projects
        .get(fx.project)
        .await
        .expect("project")
        .expect("some");
    let now = OffsetDateTime::UNIX_EPOCH;
    task.set_hand_ins(vec![HandIn {
        repo: loaded.primary_repo().expect("repo").id(),
        agent: task.assignee().expect("assignee"),
        branch: "kas/ann".into(),
        commit: "c0ffee".into(),
        at: now,
        first_at: now,
    }]);
    fx.deps.tasks.save(&task).await.expect("save");
    task
}
