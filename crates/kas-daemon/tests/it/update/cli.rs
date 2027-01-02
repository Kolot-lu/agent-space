//! `kas update` against a local release feed, with and without a daemon.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::feed_server::{Files, key, release};
use super::flow::{CURRENT, NEXT, options_for, rig};
use kas_daemon::{DataDirLock, UpdateCliArgs, UpdateOptions, run_update_cli_io};
use std::io::Cursor;
use std::path::{Path, PathBuf};

struct Run {
    code: u8,
    out: String,
    err: String,
}

async fn kas_update(
    args: UpdateCliArgs,
    options: UpdateOptions,
    answer: &str,
    terminal: bool,
) -> Run {
    let mut input = Cursor::new(answer.as_bytes().to_vec());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_update_cli_io(args, options, &mut input, &mut out, &mut err, terminal).await;
    Run {
        code,
        out: String::from_utf8_lossy(&out).into_owned(),
        err: String::from_utf8_lossy(&err).into_owned(),
    }
}

fn offline_args(data: &Path, check: bool, yes: bool) -> UpdateCliArgs {
    UpdateCliArgs {
        // Nothing listens here, so the command falls back to this host.
        bind: "127.0.0.1:9".parse().expect("addr"),
        token: Some("t".into()),
        data_dir: Some(data.to_path_buf()),
        check,
        yes,
    }
}

struct Host {
    exe: PathBuf,
    data: tempfile::TempDir,
    _dir: tempfile::TempDir,
}

fn host() -> Host {
    let dir = tempfile::tempdir().expect("exe dir");
    let exe = dir.path().join("kas");
    std::fs::write(&exe, "#!/bin/sh\necho old\n").expect("old binary");
    Host {
        exe,
        data: tempfile::tempdir().expect("data"),
        _dir: dir,
    }
}

async fn offline_on(host: &Host, files: Files, seed: u8, check: bool, yes: bool) -> Run {
    let feed = super::feed_server::start(files).await;
    let options = options_for(Some(feed.base), host.exe.clone(), seed);
    kas_update(
        offline_args(host.data.path(), check, yes),
        options,
        "",
        false,
    )
    .await
}

async fn offline(files: Files, seed: u8, check: bool, yes: bool) -> (Run, Host) {
    let host = host();
    kas_store::Store::try_open(&host.data.path().join("kas.db")).expect("create the database");
    let run = offline_on(&host, files, seed, check, yes).await;
    (run, host)
}

fn files_for(version: &str) -> Files {
    let triple = UpdateOptions::disabled().triple;
    release(version, &triple, &key(1))
}

#[tokio::test]
async fn check_exits_0_when_a_newer_release_exists() {
    let (run, host) = offline(files_for(NEXT), 1, true, false).await;
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(
        run.out.contains(&format!("{CURRENT} -> {NEXT}")),
        "{}",
        run.out
    );
    let script = std::fs::read_to_string(&host.exe).expect("exe");
    assert!(script.contains("old"), "--check must not install");
}

#[tokio::test]
async fn check_exits_2_when_nothing_is_newer() {
    let (run, _host) = offline(files_for(CURRENT), 1, true, false).await;
    assert_eq!(run.code, 2, "{}", run.err);
    assert!(run.out.contains("up to date"), "{}", run.out);
}

#[tokio::test]
async fn check_exits_1_for_an_untrusted_release() {
    let (run, _host) = offline(files_for(NEXT), 9, true, false).await;
    assert_eq!(run.code, 1);
    assert!(
        run.err.contains("release signature check failed"),
        "{}",
        run.err
    );
}

#[tokio::test]
async fn yes_installs_the_release_on_this_host() {
    let (run, host) = offline(files_for(NEXT), 1, false, true).await;
    assert_eq!(run.code, 0, "{}", run.err);
    let script = std::fs::read_to_string(&host.exe).expect("exe");
    assert!(
        script.contains(NEXT),
        "the new binary is in place: {script}"
    );
    let backups = kas_store::SqliteBackupStore::offline(host.data.path().to_path_buf())
        .list()
        .expect("list backups");
    assert_eq!(backups.len(), 1, "{backups:?}");
    let record: serde_json::Value = serde_json::from_slice(
        &std::fs::read(host.data.path().join("update-state.json")).expect("record"),
    )
    .expect("json");
    assert_eq!(record["phase"], "applying");
    assert_eq!(record["to"], NEXT);
    assert_eq!(record["backup"], backups[0].name.as_str());
    assert_eq!(record["resume"], serde_json::json!([]));
}

#[tokio::test]
async fn a_host_without_a_database_updates_with_no_backup() {
    // No database in the data directory: there is nothing to back up or to restore.
    let host = host();
    let run = offline_on(&host, files_for(NEXT), 1, false, true).await;
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(
        std::fs::read_to_string(&host.exe)
            .expect("exe")
            .contains(NEXT)
    );
    let record: serde_json::Value = serde_json::from_slice(
        &std::fs::read(host.data.path().join("update-state.json")).expect("record"),
    )
    .expect("json");
    assert_eq!(record["phase"], "applying");
    assert_eq!(record["backup"], "");
}

#[tokio::test]
async fn a_failing_backup_leaves_the_binary_untouched() {
    // A database that cannot be opened is a real failure, not an absent one.
    let host = host();
    std::fs::write(host.data.path().join("kas.db"), "not a database").expect("db");
    let run = offline_on(&host, files_for(NEXT), 1, false, true).await;
    assert_eq!(run.code, 1);
    assert!(run.err.contains("back up"), "{}", run.err);
    assert!(
        std::fs::read_to_string(&host.exe)
            .expect("exe")
            .contains("old")
    );
    assert!(!host.data.path().join("update-state.json").exists());
}

#[tokio::test]
async fn a_daemon_that_holds_the_data_dir_but_does_not_answer_blocks_the_update() {
    let host = host();
    let _held = DataDirLock::acquire(host.data.path())
        .expect("lock")
        .expect("free");
    let run = offline_on(&host, files_for(NEXT), 1, false, true).await;
    assert_eq!(run.code, 1);
    assert!(run.err.contains("holds the data directory"), "{}", run.err);
    assert!(
        std::fs::read_to_string(&host.exe)
            .expect("exe")
            .contains("old")
    );
}

#[tokio::test]
async fn declining_the_prompt_installs_nothing() {
    let feed = super::feed_server::start(files_for(NEXT)).await;
    let host = host();
    let options = options_for(Some(feed.base), host.exe.clone(), 1);
    let run = kas_update(
        offline_args(host.data.path(), false, false),
        options,
        "n\n",
        true,
    )
    .await;
    assert_eq!(run.code, 1);
    assert!(run.out.contains("Aborted"), "{}", run.out);
    assert!(
        std::fs::read_to_string(&host.exe)
            .expect("exe")
            .contains("old")
    );
}

#[tokio::test]
async fn a_running_daemon_is_asked_instead_of_updating_in_place() {
    let rig = rig(files_for(NEXT)).await;
    let (_tokens, addr) = crate::common::serve_composed(rig.composed);
    let args = UpdateCliArgs {
        bind: addr,
        token: Some("token".into()),
        data_dir: Some(rig.data.path().to_path_buf()),
        check: true,
        yes: false,
    };
    let options = options_for(None, rig.exe.clone(), 1);
    let run = kas_update(args, options, "", false).await;
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(run.out.contains(NEXT), "{}", run.out);
}

#[tokio::test]
async fn a_build_from_source_says_it_does_not_update_itself() {
    let host = host();
    let mut options = options_for(None, host.exe.clone(), 1);
    options.refusal = Some((
        kas_app::CannotInstall::DevBuild,
        "this is a development build from source; it does not update itself",
    ));

    let run = kas_update(
        offline_args(host.data.path(), false, true),
        options,
        "",
        false,
    )
    .await;

    assert_eq!(run.code, 1);
    assert!(run.err.contains("does not update itself"), "{}", run.err);
}
