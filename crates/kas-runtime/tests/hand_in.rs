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
