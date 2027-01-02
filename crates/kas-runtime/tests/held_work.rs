//! Whether the target already holds a task's own handed-in work, whatever else its branch
//! carries, and what a branch review still counts when it does.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::{HandInHead, HeldRule, Workspace};
use kas_domain::AgentName;
use kas_runtime::GitWorkspace;
use kas_runtime::testing::{git_out, init_git_repo, run_in, write_file};
use std::path::{Path, PathBuf};
use tempfile::{TempDir, tempdir};

struct Tree {
    repo: TempDir,
    _base: TempDir,
    workspace: GitWorkspace,
    path: PathBuf,
}

/// A ten-line file in main, and an agent's worktree on top of it.
async fn tree() -> Tree {
    let repo = tempdir().expect("repo");
    init_git_repo(repo.path());
    commit_on(repo.path(), "list.txt", &lines(&[]), "list");
    let base = tempdir().expect("base");
    let workspace = GitWorkspace::new(base.path().to_path_buf()).expect("workspace");
    let agent = AgentName::new("worker").expect("agent");
    let path = workspace
        .create_worktree(base.path(), &agent, repo.path())
        .await
        .expect("worktree");
    Tree {
        repo,
        _base: base,
        workspace,
        path,
    }
}

/// `line 0` to `line 9`, with the given lines replaced.
fn lines(changed: &[(usize, &str)]) -> String {
    (0..10)
        .map(|at| {
            let line = changed.iter().find(|(line, _)| *line == at);
            line.map_or_else(|| format!("line {at}\n"), |(_, text)| format!("{text}\n"))
        })
        .collect()
}

fn commit_on(dir: &Path, name: &str, body: &str, subject: &str) {
    write_file(dir, name, body);
    run_in(dir, &["git", "add", name]);
    run_in(dir, &["git", "commit", "-m", subject]);
}

impl Tree {
    async fn hand_in(&self, name: &str, body: &str, title: &str) -> HandInHead {
        write_file(&self.path, name, body);
        self.workspace
            .record_hand_in(&self.path, title)
            .await
            .expect("hand in")
    }

    /// Brings commits into main under other hashes.
    fn pick(&self, commits: &[&str]) {
        commit_on(self.repo.path(), "main.txt", "main\n", "main work");
        for commit in commits {
            run_in(self.repo.path(), &["git", "cherry-pick", commit]);
        }
    }

    async fn held(&self, base: Option<&str>, point: &HandInHead) -> Option<(HeldRule, usize)> {
        self.workspace
            .held_work(self.repo.path(), base, &point.commit, "main")
            .await
            .expect("held")
            .map(|work| (work.rule, work.commits.len()))
    }

    async fn missing(&self, point: &HandInHead) -> Vec<String> {
        self.workspace
            .missing_commits(self.repo.path(), &point.branch, &point.commit, "main")
            .await
            .expect("missing")
            .expect("counted")
            .into_iter()
            .map(|commit| commit.subject)
            .collect()
    }
}

#[tokio::test]
async fn picked_work_on_top_of_unmerged_commits_counts_from_the_earlier_hand_in() {
    let tree = tree().await;
    let below = tree.hand_in("edit.txt", "edit\n", "edit").await;
    let point = tree.hand_in("storage.txt", "fix\n", "storage").await;
    tree.pick(&[&point.commit]);

    assert_eq!(
        tree.held(Some(&below.commit), &point).await,
        Some((HeldRule::Twins, 1))
    );
    assert_eq!(tree.missing(&point).await, ["edit"]);
    // Without the earlier hand-in the commit underneath is part of the work, and missing.
    assert_eq!(tree.held(None, &point).await, None);
}

#[tokio::test]
async fn work_rebased_with_more_on_top_is_held_by_content() {
    let tree = tree().await;
    let point = tree
        .hand_in("list.txt", &lines(&[(1, "counted")]), "count")
        .await;
    // What landed has the same change and a further one, under another hash.
    commit_on(
        tree.repo.path(),
        "list.txt",
        &lines(&[(1, "counted"), (8, "cancelled")]),
        "count",
    );

    assert_eq!(tree.held(None, &point).await, Some((HeldRule::Content, 1)));
}

#[tokio::test]
async fn a_branch_that_moved_on_leaves_the_handed_in_work_held() {
    let tree = tree().await;
    let point = tree.hand_in("a.txt", "a\n", "A").await;
    commit_on(&tree.path, "b.txt", "b\n", "next");
    let next = git_out(&tree.path, &["rev-parse", "HEAD"]);

    tree.pick(&[&point.commit]);
    assert_eq!(tree.held(None, &point).await, Some((HeldRule::Twins, 1)));
    assert_eq!(tree.missing(&point).await, ["next"]);

    run_in(tree.repo.path(), &["git", "cherry-pick", &next]);
    assert_eq!(tree.missing(&point).await, Vec::<String>::new());
}

#[tokio::test]
async fn a_change_that_really_differs_is_not_held() {
    let tree = tree().await;
    let point = tree
        .hand_in("list.txt", &lines(&[(1, "counted")]), "count")
        .await;
    commit_on(
        tree.repo.path(),
        "list.txt",
        &lines(&[(1, "counted otherwise")]),
        "count",
    );

    assert_eq!(tree.held(None, &point).await, None);
    assert_eq!(tree.missing(&point).await, ["count"]);
}

#[tokio::test]
async fn undoing_unmerged_work_is_not_taken_for_merged() {
    let tree = tree().await;
    let below = tree
        .hand_in("list.txt", &lines(&[(1, "added")]), "add")
        .await;
    let point = tree.hand_in("list.txt", &lines(&[]), "undo").await;

    // Applied to main the undo changes nothing, but main never had what it undoes.
    assert_eq!(tree.held(Some(&below.commit), &point).await, None);
}

#[tokio::test]
async fn an_empty_range_holds_nothing() {
    let tree = tree().await;
    let point = tree.hand_in("a.txt", "a\n", "A").await;
    assert_eq!(tree.held(Some(&point.commit), &point).await, None);

    run_in(tree.repo.path(), &["git", "merge", &point.commit]);
    assert_eq!(tree.held(None, &point).await, None);
}

/// Commits of the worktree branch ahead of main by patch, and the files listed for them.
async fn ahead(tree: &Tree) -> (u32, Vec<String>) {
    let review = tree
        .workspace
        .branch_review(tree.repo.path(), &tree.path, "main")
        .await
        .expect("review");
    (
        review.commits_ahead,
        review.files.into_iter().map(|file| file.path).collect(),
    )
}

#[tokio::test]
async fn a_branch_review_counts_unpicked_commits_by_patch() {
    let tree = tree().await;
    let first = tree.hand_in("first.txt", "one\n", "first").await;
    tree.hand_in("second.txt", "two\n", "second").await;
    assert_eq!(ahead(&tree).await.0, 2);

    // One of them picked into main under another hash.
    tree.pick(&[&first.commit]);
    let (count, files) = ahead(&tree).await;
    assert_eq!(count, 1);
    assert!(files.contains(&"second.txt".to_owned()), "{files:?}");
}

#[tokio::test]
async fn a_branch_review_is_empty_when_every_commit_was_picked() {
    let tree = tree().await;
    let first = tree.hand_in("first.txt", "one\n", "first").await;
    let second = tree.hand_in("second.txt", "two\n", "second").await;
    tree.pick(&[&first.commit, &second.commit]);

    assert_eq!(ahead(&tree).await, (0, Vec::new()));

    // Uncommitted work still shows.
    write_file(&tree.path, "wip.txt", "wip\n");
    assert_eq!(ahead(&tree).await, (0, vec!["wip.txt".to_owned()]));
}

#[tokio::test]
async fn a_branch_review_is_empty_after_rebase_and_merge() {
    let tree = tree().await;
    let head = tree.hand_in("first.txt", "one\n", "first").await;
    tree.hand_in("second.txt", "two\n", "second").await;
    commit_on(tree.repo.path(), "main.txt", "main\n", "main work");
    // What "Rebase and merge" does: the branch is replayed on main and main moves to it.
    let repo = tree.repo.path();
    run_in(repo, &["git", "branch", "copy", &head.branch]);
    run_in(repo, &["git", "rebase", "main", "copy"]);
    run_in(repo, &["git", "checkout", "main"]);
    run_in(repo, &["git", "merge", "--ff-only", "copy"]);

    assert_eq!(ahead(&tree).await, (0, Vec::new()));
}
