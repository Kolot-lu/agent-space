//! Worktree checkpoint git integration coverage.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::AppError;
use kas_app::Workspace;
use kas_domain::AgentName;
use kas_runtime::GitWorkspace;
use kas_runtime::testing::{git_out, init_git_repo, run_in, write_file};
use std::fs;
use std::path::PathBuf;
use std::time::Instant;
use tempfile::{TempDir, tempdir};

struct CpFx {
    _repo: TempDir,
    _base: TempDir,
    ws: GitWorkspace,
    wt: PathBuf,
    task: String,
}

async fn cp_fx() -> CpFx {
    let repo = tempdir().expect("repo");
    init_git_repo(repo.path());
    let base = tempdir().expect("base");
    let ws = GitWorkspace::new(base.path().to_path_buf()).expect("ws");
    let wt = ws
        .create_worktree(
            base.path(),
            &AgentName::new("worker").expect("agent"),
            repo.path(),
        )
        .await
        .expect("wt");
    CpFx {
        _repo: repo,
        _base: base,
        ws,
        wt,
        task: "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee".into(),
    }
}

#[tokio::test]
async fn snapshot_includes_dirty_and_ignores_ignored() {
    let fx = cp_fx().await;
    write_file(&fx.wt, "tracked.txt", "base\n");
    run_in(&fx.wt, &["git", "add", "tracked.txt"]);
    run_in(&fx.wt, &["git", "commit", "-m", "base"]);
    write_file(&fx.wt, "tracked.txt", "modified\n");
    write_file(&fx.wt, "staged.txt", "staged\n");
    run_in(&fx.wt, &["git", "add", "staged.txt"]);
    write_file(&fx.wt, "gone.txt", "bye\n");
    run_in(&fx.wt, &["git", "add", "gone.txt"]);
    run_in(&fx.wt, &["git", "commit", "-m", "gone"]);
    run_in(&fx.wt, &["git", "rm", "gone.txt"]);
    write_file(&fx.wt, "untracked.txt", "new\n");
    write_file(&fx.wt, ".gitignore", "secret.log\n");
    write_file(&fx.wt, "secret.log", "nope\n");
    let before_head = git_out(&fx.wt, &["rev-parse", "HEAD"]);
    let before_index = git_out(&fx.wt, &["write-tree"]);
    let before_status = git_out(&fx.wt, &["status", "--porcelain"]);
    let checkpoint = fx
        .ws
        .create_checkpoint(&fx.wt, &fx.task, "snap", None)
        .await
        .expect("create");
    assert_eq!(checkpoint.number, 1);
    assert_eq!(checkpoint.head, before_head);
    assert_eq!(git_out(&fx.wt, &["rev-parse", "HEAD"]), before_head);
    assert_eq!(git_out(&fx.wt, &["write-tree"]), before_index);
    assert_eq!(git_out(&fx.wt, &["status", "--porcelain"]), before_status);
    assert!(fx.wt.join("secret.log").exists());
    let list = fx
        .ws
        .list_checkpoints(&fx.wt, &fx.task)
        .await
        .expect("list");
    assert_eq!(list.current, Some(1));
}

#[tokio::test]
async fn numbering_create_only_and_cap() {
    let fx = cp_fx().await;
    for i in 1..=52 {
        write_file(&fx.wt, "n.txt", &format!("{i}\n"));
        let cp = fx
            .ws
            .create_checkpoint(&fx.wt, &fx.task, &format!("n{i}"), None)
            .await
            .expect("create");
        assert_eq!(cp.number, i);
    }
    let list = fx
        .ws
        .list_checkpoints(&fx.wt, &fx.task)
        .await
        .expect("list");
    assert_eq!(list.items.len(), 50);
    assert_eq!(list.items.first().unwrap().number, 52);
    assert_eq!(list.items.last().unwrap().number, 3);
}

#[tokio::test]
async fn list_stats_current_and_diff() {
    let fx = cp_fx().await;
    write_file(&fx.wt, "a.txt", "one\n");
    let first = fx
        .ws
        .create_checkpoint(&fx.wt, &fx.task, "first", None)
        .await
        .expect("first");
    write_file(&fx.wt, "a.txt", "one\ntwo\n");
    write_file(&fx.wt, "b.txt", "b\n");
    let second = fx
        .ws
        .create_checkpoint(&fx.wt, &fx.task, "second", None)
        .await
        .expect("second");
    assert!(second.files >= 1);
    let list = fx
        .ws
        .list_checkpoints(&fx.wt, &fx.task)
        .await
        .expect("list");
    assert_eq!(list.items[0].number, second.number);
    assert_eq!(list.items[1].number, first.number);
    assert_eq!(list.current, Some(second.number));
    write_file(&fx.wt, "c.txt", "c\n");
    let diff = fx
        .ws
        .checkpoint_diff(&fx.wt, &fx.task, second.number)
        .await
        .expect("diff");
    assert!(diff.iter().any(|f| f.path == "c.txt"));
}

#[tokio::test]
async fn restore_exact_and_undo() {
    let fx = cp_fx().await;
    write_file(&fx.wt, "keep.txt", "v1\n");
    write_file(&fx.wt, "drop-me.txt", "tmp\n");
    write_file(&fx.wt, ".gitignore", "build/\n");
    write_file(&fx.wt, "build/cache.bin", "x");
    let first = fx
        .ws
        .create_checkpoint(&fx.wt, &fx.task, "v1", None)
        .await
        .expect("v1");
    write_file(&fx.wt, "keep.txt", "v2\n");
    fs::remove_file(fx.wt.join("drop-me.txt")).expect("rm");
    write_file(&fx.wt, "extra.txt", "later\n");
    let second = fx
        .ws
        .create_checkpoint(&fx.wt, &fx.task, "v2", None)
        .await
        .expect("v2");
    fx.ws
        .restore_checkpoint(&fx.wt, &fx.task, first.number)
        .await
        .expect("restore v1");
    assert_eq!(fs::read_to_string(fx.wt.join("keep.txt")).unwrap(), "v1\n");
    assert!(fx.wt.join("drop-me.txt").exists());
    assert!(!fx.wt.join("extra.txt").exists());
    assert!(fx.wt.join("build/cache.bin").exists());
    assert_ne!(git_out(&fx.wt, &["status", "--porcelain"]), "");
    let backup = fx
        .ws
        .create_checkpoint(&fx.wt, &fx.task, "backup", None)
        .await
        .expect("backup");
    write_file(&fx.wt, "keep.txt", "v3\n");
    fx.ws
        .restore_checkpoint(&fx.wt, &fx.task, second.number)
        .await
        .expect("restore v2");
    assert_eq!(fs::read_to_string(fx.wt.join("keep.txt")).unwrap(), "v2\n");
    fx.ws
        .restore_checkpoint(&fx.wt, &fx.task, backup.number)
        .await
        .expect("undo");
    assert_eq!(fs::read_to_string(fx.wt.join("keep.txt")).unwrap(), "v1\n");
}

#[tokio::test]
async fn missing_identity_does_not_block() {
    let repo = tempdir().expect("repo");
    init_git_repo(repo.path());
    run_in(repo.path(), &["git", "config", "--unset", "user.name"]);
    run_in(repo.path(), &["git", "config", "--unset", "user.email"]);
    write_file(repo.path(), "x.txt", "x\n");
    let base = tempdir().expect("base");
    let ws = GitWorkspace::new(base.path().to_path_buf()).expect("ws");
    let cp = ws
        .create_checkpoint(
            repo.path(),
            "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb",
            "no-id",
            None,
        )
        .await
        .expect("checkpoint without user identity");
    assert_eq!(cp.number, 1);
}

#[tokio::test]
async fn invalid_task_rejected() {
    let fx = cp_fx().await;
    let err = fx
        .ws
        .create_checkpoint(&fx.wt, "bad/task", "x", None)
        .await
        .expect_err("invalid");
    assert!(matches!(err, AppError::Validation(_)));
}

#[tokio::test]
async fn concurrent_creates_distinct_numbers_and_trees() {
    let fx = cp_fx().await;
    write_file(&fx.wt, "shared.txt", "same\n");
    let (left, right) = tokio::join!(
        fx.ws.create_checkpoint(&fx.wt, &fx.task, "left", None),
        fx.ws.create_checkpoint(&fx.wt, &fx.task, "right", None),
    );
    let left = left.expect("left");
    let right = right.expect("right");
    assert_ne!(left.number, right.number);
    assert_ne!(left.commit, right.commit);
    let mut numbers = [left.number, right.number];
    numbers.sort_unstable();
    assert_eq!(numbers, [1, 2]);
    let left_tree = git_out(&fx.wt, &["rev-parse", &format!("{}^{{tree}}", left.commit)]);
    let right_tree = git_out(
        &fx.wt,
        &["rev-parse", &format!("{}^{{tree}}", right.commit)],
    );
    assert_eq!(left_tree, right_tree);
    let list = fx
        .ws
        .list_checkpoints(&fx.wt, &fx.task)
        .await
        .expect("list");
    assert_eq!(list.items.len(), 2);
}

#[tokio::test]
async fn create_with_fixed_number_and_conflict() {
    let fx = cp_fx().await;
    write_file(&fx.wt, "n.txt", "1\n");
    let first = fx
        .ws
        .create_checkpoint(&fx.wt, &fx.task, "fixed", Some(3))
        .await
        .expect("create at 3");
    assert_eq!(first.number, 3);
    let err = fx
        .ws
        .create_checkpoint(&fx.wt, &fx.task, "again", Some(3))
        .await
        .expect_err("conflict");
    assert!(matches!(err, AppError::Conflict(_)));
}

#[tokio::test]
#[ignore = "manual perf; run once and report"]
async fn snapshot_perf_20000_files() {
    let fx = cp_fx().await;
    for i in 0..20_000 {
        let dir = fx.wt.join(format!("d{}", i % 200));
        fs::create_dir_all(&dir).expect("mkdir");
        fs::write(dir.join(format!("f{i}.txt")), format!("{i}\n")).expect("write");
    }
    run_in(&fx.wt, &["git", "add", "-A"]);
    run_in(&fx.wt, &["git", "commit", "-m", "bulk"]);
    write_file(&fx.wt, "d0/changed.txt", "change\n");
    let start = Instant::now();
    fx.ws
        .create_checkpoint(&fx.wt, &fx.task, "perf", None)
        .await
        .expect("perf");
    let elapsed = start.elapsed();
    eprintln!("checkpoint 20k files: {elapsed:?}");
    assert!(elapsed.as_secs_f64() < 1.0, "{elapsed:?}");
}
