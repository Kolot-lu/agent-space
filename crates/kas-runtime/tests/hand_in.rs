//! A hand-in commit is reviewed and merged without whatever the agent did afterwards.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::{CandidateOutcome, MergeOutcome, Workspace};
use kas_domain::AgentName;
use kas_runtime::GitWorkspace;
use kas_runtime::testing::{git_out, init_git_repo, run_in, write_file};
use std::path::PathBuf;
use tempfile::{TempDir, tempdir};

async fn agent_tree() -> (TempDir, TempDir, GitWorkspace, PathBuf) {
    let repo = tempdir().expect("repo");
    init_git_repo(repo.path());
    let base = tempdir().expect("base");
    let workspace = GitWorkspace::new(base.path().to_path_buf()).expect("workspace");
    let agent = AgentName::new("worker").expect("agent");
    let tree = workspace
        .create_worktree(base.path(), &agent, repo.path())
        .await
        .expect("worktree");
    (repo, base, workspace, tree)
}

#[tokio::test]
async fn later_commits_and_dirty_files_stay_with_the_agent() {
    let (repo, _base, workspace, tree) = agent_tree().await;

    write_file(&tree, "a.txt", "a\n");
    let point = workspace
        .record_hand_in(&tree, "Task A")
        .await
        .expect("hand in");
    write_file(&tree, "b.txt", "b\n");
    run_in(&tree, &["git", "add", "b.txt"]);
    run_in(&tree, &["git", "commit", "-m", "b"]);
    write_file(&tree, "dirty.txt", "wip\n");
    let head = git_out(&tree, &["rev-parse", "HEAD"]);

    let review = workspace
        .commit_review(repo.path(), &point.branch, "main", &point.commit)
        .await
        .expect("review");
    let paths: Vec<&str> = review.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(paths, ["a.txt"]);
    assert_eq!((review.commits_ahead, review.uncommitted_files), (1, 0));
    let candidate = workspace
        .candidate_commit(repo.path(), &point.commit, "main", "Task A")
        .await
        .expect("candidate");
    assert!(matches!(candidate, CandidateOutcome::Ready { .. }));

    let outcome = workspace
        .merge_commit(repo.path(), &point.commit, "main", "Task A")
        .await
        .expect("merge");
    assert!(matches!(outcome, MergeOutcome::Merged { .. }));
    assert_eq!(
        git_out(repo.path(), &["ls-tree", "--name-only", "main"])
            .lines()
            .filter(|name| ["a.txt", "b.txt", "dirty.txt"].contains(name))
            .collect::<Vec<_>>(),
        ["a.txt"]
    );
    assert_eq!(git_out(&tree, &["rev-parse", "HEAD"]), head);
    assert!(git_out(&tree, &["status", "--porcelain"]).contains("dirty.txt"));

    let again = workspace
        .merge_commit(repo.path(), &point.commit, "main", "Task A")
        .await
        .expect("merge again");
    assert_eq!(again, MergeOutcome::NothingToMerge);
}

#[tokio::test]
async fn a_rebase_keeps_the_point_mergeable_and_the_next_task_stays_clean() {
    let (repo, _base, workspace, tree) = agent_tree().await;
    write_file(&tree, "a.txt", "a\n");
    let first = workspace
        .record_hand_in(&tree, "Task A")
        .await
        .expect("hand in A");
    workspace
        .keep_commit(repo.path(), "task-a", &first.commit)
        .await
        .expect("keep");

    // Main moves on and the agent rebases before handing in the next task.
    write_file(repo.path(), "main.txt", "main\n");
    run_in(repo.path(), &["git", "add", "main.txt"]);
    run_in(repo.path(), &["git", "commit", "-m", "main"]);
    run_in(&tree, &["git", "rebase", "main"]);
    write_file(&tree, "b.txt", "b\n");
    let second = workspace
        .record_hand_in(&tree, "Task B")
        .await
        .expect("hand in B");
    run_in(
        repo.path(),
        &["git", "reflog", "expire", "--expire=now", "--all"],
    );
    run_in(repo.path(), &["git", "gc", "--prune=now"]);
    assert!(
        workspace
            .commit_exists(repo.path(), &first.commit)
            .await
            .expect("exists")
    );

    for point in [&first, &second] {
        let outcome = workspace
            .merge_commit(repo.path(), &point.commit, "main", "merge")
            .await
            .expect("merge");
        assert!(
            matches!(outcome, MergeOutcome::Merged { .. }),
            "{outcome:?}"
        );
    }
    workspace
        .release_commit(repo.path(), "task-a")
        .await
        .expect("release");
    workspace
        .release_commit(repo.path(), "task-a")
        .await
        .expect("release twice");
    assert_eq!(git_out(repo.path(), &["for-each-ref", "refs/kas"]), "");
}

fn commit_on_main(repo: &std::path::Path, name: &str, body: &str) {
    write_file(repo, name, body);
    run_in(repo, &["git", "add", name]);
    run_in(repo, &["git", "commit", "-m", "main work"]);
}

/// Brings `commit` into main under another hash, as a cherry-pick or a rebase does.
fn pick_into_main(repo: &std::path::Path, commit: &str) {
    commit_on_main(repo, "main.txt", "main\n");
    run_in(repo, &["git", "cherry-pick", commit]);
}

#[tokio::test]
async fn work_picked_into_main_has_nothing_left_to_merge() {
    let (repo, _base, workspace, tree) = agent_tree().await;
    write_file(&tree, "a.txt", "agent\n");
    let point = workspace
        .record_hand_in(&tree, "Task A")
        .await
        .expect("hand in");
    pick_into_main(repo.path(), &point.commit);
    // Main goes on changing the same file, so only the patch still says it is there.
    commit_on_main(repo.path(), "a.txt", "agent\nmain\n");
    let main = git_out(repo.path(), &["rev-parse", "main"]);

    let review = workspace
        .commit_review(repo.path(), &point.branch, "main", &point.commit)
        .await
        .expect("review");
    assert_eq!((review.commits_ahead, review.files.len()), (0, 0));
    assert!(review.conflicts.is_empty(), "{:?}", review.conflicts);
    let outcome = workspace
        .merge_commit(repo.path(), &point.commit, "main", "Task A")
        .await
        .expect("merge");
    assert_eq!(outcome, MergeOutcome::NothingToMerge);
    let candidate = workspace
        .candidate_commit(repo.path(), &point.commit, "main", "Task A")
        .await
        .expect("candidate");
    assert_eq!(candidate, CandidateOutcome::NothingToMerge);
    let pairs = workspace
        .lookalikes(repo.path(), &point.commit, "main")
        .await
        .expect("lookalikes");
    assert!(pairs.is_empty(), "{pairs:?}");
    assert_eq!(git_out(repo.path(), &["rev-parse", "main"]), main);
}

#[tokio::test]
async fn a_rebase_that_changed_the_work_is_reported_as_a_lookalike() {
    let (repo, _base, workspace, tree) = agent_tree().await;
    write_file(&tree, "a.txt", "agent\n");
    let point = workspace
        .record_hand_in(&tree, "Task A")
        .await
        .expect("hand in");
    commit_on_main(repo.path(), "a.txt", "main\n");

    // Rebased onto main by hand, with the conflict resolved, keeping author and message.
    let pick = ["git", "cherry-pick", "--no-commit", "-X", "theirs"];
    run_in(repo.path(), &[&pick[..], &[point.commit.as_str()]].concat());
    write_file(repo.path(), "a.txt", "main and agent\n");
    run_in(repo.path(), &["git", "add", "a.txt"]);
    run_in(repo.path(), &["git", "commit", "-C", &point.commit]);
    let copy = git_out(repo.path(), &["rev-parse", "main"])
        .trim()
        .to_owned();

    let pairs = workspace
        .lookalikes(repo.path(), &point.commit, "main")
        .await
        .expect("lookalikes");
    assert_eq!(pairs, [(point.commit.clone(), copy)]);
    let review = workspace
        .commit_review(repo.path(), &point.branch, "main", &point.commit)
        .await
        .expect("review");
    assert_eq!(review.commits_ahead, 1);
}

#[tokio::test]
async fn an_amended_commit_is_not_taken_for_the_picked_one() {
    let (repo, _base, workspace, tree) = agent_tree().await;
    write_file(&tree, "a.txt", "first\n");
    let first = workspace
        .record_hand_in(&tree, "Task A")
        .await
        .expect("hand in");
    pick_into_main(repo.path(), &first.commit);
    let copy = git_out(repo.path(), &["rev-parse", "main"])
        .trim()
        .to_owned();

    // Amending keeps author, time and subject; only the patch tells the two apart.
    write_file(&tree, "a.txt", "second\n");
    run_in(&tree, &["git", "add", "a.txt"]);
    run_in(&tree, &["git", "commit", "--amend", "--no-edit"]);
    let second = workspace
        .record_hand_in(&tree, "Task A")
        .await
        .expect("hand in again");

    let pairs = workspace
        .lookalikes(repo.path(), &second.commit, "main")
        .await
        .expect("lookalikes");
    assert_eq!(pairs, [(second.commit.clone(), copy)]);
    let review = workspace
        .commit_review(repo.path(), &second.branch, "main", &second.commit)
        .await
        .expect("review");
    assert_eq!(review.commits_ahead, 1);
    let outcome = workspace
        .merge_commit(repo.path(), &second.commit, "main", "Task A")
        .await
        .expect("merge");
    assert_ne!(outcome, MergeOutcome::NothingToMerge);
}

#[tokio::test]
async fn only_unreviewed_work_counts_as_a_moved_branch() {
    let (repo, _base, workspace, tree) = agent_tree().await;
    write_file(&tree, "a.txt", "a\n");
    let point = workspace
        .record_hand_in(&tree, "Task A")
        .await
        .expect("hand in");
    let unseen = async |commit: &str| {
        workspace
            .unseen_head(repo.path(), &point.branch, commit, "main")
            .await
            .expect("head")
    };
    assert_eq!(unseen(&point.commit).await, None);

    write_file(&tree, "b.txt", "b\n");
    run_in(&tree, &["git", "add", "b.txt"]);
    run_in(&tree, &["git", "commit", "-m", "b"]);
    let head = git_out(&tree, &["rev-parse", "HEAD"]);
    assert_eq!(unseen(&point.commit).await, Some(head.trim().to_owned()));

    // A branch put back on main, or one that only fell behind, holds nothing to review.
    run_in(&tree, &["git", "reset", "--hard", "main"]);
    assert_eq!(unseen(&point.commit).await, None);
    let gone = workspace
        .unseen_head(repo.path(), "no/such/branch", &point.commit, "main")
        .await
        .expect("missing branch");
    assert_eq!(gone, None);
}
