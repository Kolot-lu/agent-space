//! `kas import` end to end against temp data dirs and local git remotes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::ports::SecretRepo;
use kas_app::{ArchiveOptions, ImportMode, ProjectRepo, TaskRepo};
use kas_daemon::{ExportCliArgs, ImportCliArgs, run_export_io, run_import_io};
use kas_domain::{ProjectId, Repo, RepoId, RepoName};
use kas_store::Store;
use std::path::{Path, PathBuf};
use std::process::Command;
use uuid::Uuid;

const PROJECT: u128 = 9101;

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .expect("git");
    assert!(
        status.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&status.stderr)
    );
}

/// A bare repository with one commit, usable as a remote.
fn bare_remote(root: &Path, name: &str) -> PathBuf {
    let seed = root.join(format!("{name}-seed"));
    std::fs::create_dir_all(&seed).expect("seed");
    git(&seed, &["init", "-q", "-b", "main"]);
    std::fs::write(seed.join("README.md"), name).expect("file");
    git(&seed, &["add", "."]);
    git(&seed, &["commit", "-q", "-m", "init"]);
    let bare = root.join(format!("{name}.git"));
    git(
        root,
        &[
            "clone",
            "-q",
            "--bare",
            &seed.to_string_lossy(),
            &bare.to_string_lossy(),
        ],
    );
    bare
}

fn clone_of(remote: &Path, into: &Path) {
    std::fs::create_dir_all(into.parent().expect("parent")).expect("parent");
    git(
        into.parent().expect("parent"),
        &[
            "clone",
            "-q",
            &remote.to_string_lossy(),
            &into.to_string_lossy(),
        ],
    );
}

struct World {
    dir: tempfile::TempDir,
    source: PathBuf,
    remote: PathBuf,
}

async fn world() -> World {
    let dir = tempfile::tempdir().expect("temp");
    let source = dir.path().join("source");
    std::fs::create_dir_all(&source).expect("source");
    let remote = bare_remote(dir.path(), "core");
    let work = dir.path().join("src-work").join("core");
    clone_of(&remote, &work);
    let store = Store::open(&source.join("kas.db")).expect("store");
    let project = ProjectId::from_uuid(Uuid::from_u128(PROJECT));
    let repo = Repo::new(
        RepoId::from_uuid(Uuid::from_u128(9102)),
        project,
        RepoName::new("core").expect("repo"),
        work,
        "main".into(),
        Some(remote.to_string_lossy().into_owned()),
        vec![],
    )
    .expect("repo");
    let root = repo.path().to_path_buf();
    let project =
        crate::archive_cli::save_project(&store, PROJECT, "Move Me", root, vec![repo]).await;
    crate::archive_cli::save_task(&store, project, 9103, "Carry over").await;
    World {
        dir,
        source,
        remote,
    }
}

async fn export(world: &World) -> PathBuf {
    let file = world.dir.path().join("move.agentspace");
    let (mut out, mut err) = (Vec::new(), Vec::new());
    run_export_io(
        ExportCliArgs {
            data_dir: Some(world.source.clone()),
            projects: vec!["Move Me".into()],
            all: false,
            options: ArchiveOptions::default(),
            output: file.clone(),
        },
        &mut out,
        &mut err,
    )
    .await
    .expect("export");
    file
}

/// An empty device: a database and nothing else.
fn target(world: &World, name: &str) -> PathBuf {
    let data = world.dir.path().join(name);
    std::fs::create_dir_all(&data).expect("target");
    drop(Store::open(&data.join("kas.db")).expect("store"));
    data
}

fn import_args(data: &Path, file: &Path, mode: Option<ImportMode>) -> ImportCliArgs {
    ImportCliArgs {
        data_dir: Some(data.to_path_buf()),
        file: file.to_path_buf(),
        dry_run: false,
        mode,
        repos: vec![],
        confirm_mismatch: false,
    }
}

async fn run(args: ImportCliArgs) -> (Result<(), u8>, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let result = run_import_io(args, &mut out, &mut err).await;
    (
        result,
        String::from_utf8(out).expect("utf8"),
        String::from_utf8(err).expect("utf8"),
    )
}

fn open(data: &Path) -> Store {
    Store::open(&data.join("kas.db")).expect("store")
}

fn backups(data: &Path) -> usize {
    std::fs::read_dir(data.join("backups")).map_or(0, Iterator::count)
}

#[tokio::test(flavor = "multi_thread")]
async fn dry_run_prints_the_preview_and_writes_nothing() {
    let world = world().await;
    let file = export(&world).await;
    let data = target(&world, "dry");
    let mut args = import_args(&data, &file, None);
    args.dry_run = true;
    let (result, out, err) = run(args).await;
    assert_eq!(result, Ok(()), "{err}");
    assert!(out.contains("Move Me") && out.contains("Dry run"), "{out}");
    assert!(
        !out.contains("upgrade"),
        "empty files need no upgrade: {out}"
    );
    assert_eq!(open(&data).projects().list().await.expect("list").len(), 0);
    assert_eq!(backups(&data), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn import_needs_a_mode() {
    let world = world().await;
    let file = export(&world).await;
    let data = target(&world, "nomode");
    let (result, _, err) = run(import_args(&data, &file, None)).await;
    assert_eq!(result, Err(2));
    assert!(err.contains("--mode"), "{err}");
}

#[tokio::test(flavor = "multi_thread")]
async fn copy_into_the_same_device_makes_a_second_project_after_a_backup() {
    let world = world().await;
    let file = export(&world).await;
    let (result, out, err) = run(import_args(&world.source, &file, Some(ImportMode::Copy))).await;
    assert_eq!(result, Ok(()), "{err}");
    assert!(out.contains("imported as"), "{out}");
    assert!(
        out.contains("linked"),
        "the archived folder is already here: {out}"
    );
    let store = open(&world.source);
    let projects = store.projects().list().await.expect("list");
    assert_eq!(projects.len(), 2);
    assert_ne!(projects[0].id(), projects[1].id());
    assert!(backups(&world.source) >= 1, "no backup before the import");
    let copy = projects
        .iter()
        .find(|p| p.id().to_string() != Uuid::from_u128(PROJECT).to_string())
        .expect("copy");
    let tasks = store
        .tasks()
        .list_by_project(copy.id())
        .await
        .expect("tasks");
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].project_id(), copy.id());
    let _ = std::marker::PhantomData::<dyn SecretRepo>;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_missing_repo_is_cloned_from_its_remote() {
    let world = world().await;
    let file = export(&world).await;
    let data = target(&world, "clone");
    let into = world.dir.path().join("fresh");
    let mut args = import_args(&data, &file, Some(ImportMode::Replace));
    args.repos = vec![format!("core=clone:{}", into.display())];
    let (result, out, err) = run(args).await;
    assert_eq!(result, Ok(()), "{err}");
    assert!(out.contains("cloned into"), "{out}");
    assert!(into.join("core").join(".git").exists());
    let project = open(&data).projects().list().await.expect("list").remove(0);
    assert_eq!(project.repos()[0].path(), into.join("core"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_with_another_remote_needs_confirmation() {
    let world = world().await;
    let file = export(&world).await;
    let other = bare_remote(world.dir.path(), "other");
    let wrong = world.dir.path().join("wrong");
    clone_of(&other, &wrong);
    let data = target(&world, "mismatch");
    let mut args = import_args(&data, &file, Some(ImportMode::Copy));
    args.repos = vec![format!("core={}", wrong.display())];
    let (result, out, _) = run(args.clone()).await;
    assert_eq!(result, Err(1), "{out}");
    assert!(out.contains("FAILED") && out.contains("confirm"), "{out}");
    assert_eq!(open(&data).projects().list().await.expect("list").len(), 0);
    args.confirm_mismatch = true;
    let (result, out, err) = run(args).await;
    assert_eq!(result, Ok(()), "{out}{err}");
    let project = open(&data).projects().list().await.expect("list").remove(0);
    assert_eq!(project.repos()[0].path(), wrong);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_with_the_same_remote_is_accepted_and_a_plain_folder_is_not() {
    let world = world().await;
    let file = export(&world).await;
    let same = world.dir.path().join("same");
    clone_of(&world.remote, &same);
    let data = target(&world, "same");
    let mut args = import_args(&data, &file, Some(ImportMode::Copy));
    args.repos = vec![format!("core={}", same.display())];
    let (result, out, err) = run(args).await;
    assert_eq!(result, Ok(()), "{out}{err}");
    let plain = world.dir.path().join("plain");
    std::fs::create_dir_all(&plain).expect("plain");
    let data = target(&world, "plain");
    let mut args = import_args(&data, &file, Some(ImportMode::Copy));
    args.repos = vec![format!("core={}", plain.display())];
    let (result, out, _) = run(args).await;
    assert_eq!(result, Err(1));
    assert!(out.contains("not a git repository"), "{out}");
}
