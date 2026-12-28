//! Multi-checkout review and approve behaviour.

use super::*;
use kas_domain::RepoCheckout;
use std::path::PathBuf;

fn rid(n: u128) -> RepoId {
    RepoId::from_uuid(Uuid::from_u128(n))
}

async fn add_web_repo(fx: &Fixture) {
    let mut project = fx.deps.projects.get(fx.project).await.unwrap().unwrap();
    let path = project.root().join("web");
    std::fs::create_dir_all(&path).ok();
    let name = RepoName::new("web").expect("web name");
    let extra =
        Repo::new(rid(3), fx.project, name, path, "main".into(), None, vec![]).expect("web repo");
    let mut repos = project.repos().to_vec();
    repos.push(extra);
    project.set_repos(repos).expect("set repos");
    fx.deps.projects.save(&project).await.expect("save project");
}

async fn two_checkout_worker(fx: &Fixture) -> Agent {
    add_web_repo(fx).await;
    seed_agent(
        fx,
        "multi",
        AgentKind::Worker,
        Some(AgentWorkspace::Worktree {
            cwd: PathBuf::from("/wt/app"),
            repo: rid(2),
            others: vec![RepoCheckout {
                repo: rid(3),
                path: PathBuf::from("/wt/web"),
            }],
            read_only: Vec::new(),
        }),
    )
    .await
}

fn empty(branch: &str) -> BranchReview {
    BranchReview {
        branch: branch.into(),
        target: "main".into(),
        commits_ahead: 0,
        files: Vec::new(),
        uncommitted_files: 0,
        conflicts: Vec::new(),
    }
}

fn ahead(branch: &str) -> BranchReview {
    let mut r = empty(branch);
    r.commits_ahead = 1;
    r
}

fn conflicted(branch: &str, path: &str) -> BranchReview {
    let mut r = ahead(branch);
    r.conflicts = vec![path.into()];
    r
}

async fn prep(fx: &Fixture, a: BranchReview, b: BranchReview) -> (Agent, TaskId) {
    let _ = seed_coord(fx).await;
    let worker = two_checkout_worker(fx).await;
    fx.workspace.push_branch_review(Ok(a));
    fx.workspace.push_branch_review(Ok(b));
    let task = task_in_review(fx, Some(worker.id())).await;
    (worker, task.id())
}

async fn approve(fx: &Fixture, task: TaskId) -> ApproveOutcome {
    fx.review
        .approve(ProjectScope::Owner, task)
        .await
        .expect("approve")
}

async fn status(fx: &Fixture, task: TaskId) -> TaskStatus {
    fx.tasks
        .get(ProjectScope::Owner, task)
        .await
        .unwrap()
        .status()
        .clone()
}

#[tokio::test]
async fn get_lists_two_checkouts_primary_first_and_empty_repo() {
    let fx = fixture().await;
    let worker = two_checkout_worker(&fx).await;
    fx.workspace.push_branch_review(Ok(ahead("kas/x/app")));
    fx.workspace.push_branch_review(Ok(empty("kas/x/web")));
    let review = fx
        .review
        .get(
            ProjectScope::Owner,
            task_in_review(&fx, Some(worker.id())).await.id(),
        )
        .await
        .expect("get");
    let ReviewTarget::Worktrees { repos } = review.target else {
        panic!("expected worktrees");
    };
    assert_eq!(repos.len(), 2);
    assert_eq!(
        (repos[0].repo_name.as_str(), repos[0].review.commits_ahead),
        ("app", 1)
    );
    assert_eq!(
        (repos[1].repo_name.as_str(), repos[1].review.commits_ahead),
        ("web", 0)
    );
}

#[tokio::test]
async fn approve_conflict_in_second_repo_merges_nothing() {
    let fx = fixture().await;
    let (_w, id) = prep(&fx, ahead("kas/x/app"), conflicted("kas/x/web", "web.ts")).await;
    assert!(matches!(
        approve(&fx, id).await,
        ApproveOutcome::Conflicts { .. }
    ));
    assert_eq!(status(&fx, id).await, TaskStatus::Review);
}

#[tokio::test]
async fn approve_stale_second_repo_merges_nothing() {
    let fx = fixture().await;
    let (_w, id) = prep(&fx, ahead("kas/x/app"), ahead("kas/x/web")).await;
    let task = fx.tasks.get(ProjectScope::Owner, id).await.expect("task");
    let web = task.hand_in(rid(3)).expect("web point").commit.clone();
    fx.workspace.move_branch(&web, "f00dbeefcafe");

    let error = fx
        .review
        .approve(ProjectScope::Owner, id)
        .await
        .expect_err("stale repo");
    assert!(error.to_string().contains("web: "), "{error}");
    assert_eq!(fx.workspace.used_hand_ins(), Vec::<String>::new());
    assert_eq!(status(&fx, id).await, TaskStatus::Review);
}

#[tokio::test]
async fn approve_dirty_target_merges_nothing() {
    let fx = fixture().await;
    let (_w, id) = prep(&fx, ahead("kas/x/app"), ahead("kas/x/web")).await;
    fx.workspace.push_target_dirty(Ok(vec!["dirty.txt".into()]));
    fx.workspace.push_target_dirty(Ok(Vec::new()));
    assert!(matches!(
        approve(&fx, id).await,
        ApproveOutcome::TargetDirty { .. }
    ));
    assert_eq!(status(&fx, id).await, TaskStatus::Review);
}

#[tokio::test]
async fn approve_both_clean_done_with_two_merges() {
    let fx = fixture().await;
    let (_w, id) = prep(&fx, ahead("kas/x/app"), empty("kas/x/web")).await;
    fx.workspace.push_merge_outcome(Ok(MergeOutcome::Merged {
        commit: "aaaaaaaa".into(),
    }));
    fx.workspace
        .push_merge_outcome(Ok(MergeOutcome::NothingToMerge));
    let outcome = approve(&fx, id).await;
    let ApproveOutcome::Done { merges } = outcome else {
        panic!("expected Done, got {outcome:?}");
    };
    assert_eq!(merges.len(), 2);
    assert_eq!(merges[0].commit.as_deref(), Some("aaaaaaaa"));
    assert_eq!(merges[1].commit, None);
    assert_eq!(status(&fx, id).await, TaskStatus::Done);
}

async fn partial_after_ok_then(
    fx: &Fixture,
    second: AppResult<MergeOutcome>,
) -> (TaskId, ApproveOutcome) {
    let (_w, id) = prep(fx, ahead("kas/x/app"), ahead("kas/x/web")).await;
    fx.workspace.push_merge_outcome(Ok(MergeOutcome::Merged {
        commit: "ok1".into(),
    }));
    fx.workspace.push_merge_outcome(second);
    (id, approve(fx, id).await)
}

#[tokio::test]
async fn approve_race_after_precheck_is_partial() {
    let fx = fixture().await;
    let (id, outcome) = partial_after_ok_then(
        &fx,
        Ok(MergeOutcome::Conflicts {
            files: vec!["race.ts".into()],
        }),
    )
    .await;
    assert!(matches!(outcome, ApproveOutcome::Partial { .. }));
    assert_eq!(status(&fx, id).await, TaskStatus::Review);
}

#[tokio::test]
async fn approve_git_error_after_first_merge_is_partial() {
    let fx = fixture().await;
    let (id, outcome) =
        partial_after_ok_then(&fx, Err(AppError::Runtime("merge failed".into()))).await;
    let ApproveOutcome::Partial {
        merged,
        stopped,
        reason,
    } = outcome
    else {
        panic!("expected Partial, got {outcome:?}");
    };
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].commit.as_deref(), Some("ok1"));
    assert_eq!(stopped.files, [] as [String; 0]);
    assert!(reason.contains("merge failed"));
    assert_eq!(status(&fx, id).await, TaskStatus::Review);
}

#[tokio::test]
async fn every_checkout_merges_its_own_handed_in_commit() {
    let fx = fixture().await;
    let (_, task) = prep(&fx, ahead("kas/multi"), ahead("kas/multi")).await;
    approve(&fx, task).await;
    let loaded = fx.tasks.get(ProjectScope::Owner, task).await.unwrap();
    let points: Vec<String> = loaded
        .hand_ins()
        .iter()
        .map(|item| item.commit.clone())
        .collect();
    assert_eq!(points.len(), 2);
    assert_eq!(fx.workspace.used_hand_ins(), points);
}

#[tokio::test]
async fn a_checkout_the_target_already_holds_is_left_out_of_the_merge() {
    let fx = fixture().await;
    let (_worker, task) = prep(&fx, ahead("kas/x/app"), conflicted("kas/x/web", "a.rs")).await;
    fx.workspace
        .hold_in_target("handed-2", kas_app::HeldRule::Twins);
    fx.workspace.push_merge_outcome(Ok(MergeOutcome::Merged {
        commit: "merge".into(),
    }));

    let ApproveOutcome::Done { merges } = approve(&fx, task).await else {
        panic!("expected done");
    };
    let got: Vec<_> = merges
        .iter()
        .map(|m| (m.commit.as_deref(), m.note.as_deref()))
        .collect();
    assert_eq!(
        got,
        [(Some("merge"), None), (None, Some("already in main"))]
    );
    assert_eq!(fx.workspace.used_hand_ins(), ["handed-1"]);
    assert_eq!(status(&fx, task).await, TaskStatus::Done);
}
