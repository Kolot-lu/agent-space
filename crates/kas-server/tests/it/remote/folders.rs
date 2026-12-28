//! Folder browsing and cloning over a real socket.

use super::super::ws_client::FakeConnector;
use super::support::{client, daemon_key, device_connect, paired, serve_remote_with};
use kas_app::testing::FakeRepoCloner;
use kas_domain::DevicePermission as Domain;
use kas_protocol::{Command, CommandOutput, ErrorCode, Outcome, RequestId};
use kas_server::DeviceFolders;
use kas_server::testing::{
    RemoteOptions, UiHarness, WsStream, connect, expect_success, expect_welcome, hello_message,
    send_client, send_request, serve_ui_with,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn folders(home: &Path) -> Arc<DeviceFolders> {
    folders_with(home, Arc::new(FakeRepoCloner::new()))
}

fn folders_with(home: &Path, cloner: Arc<FakeRepoCloner>) -> Arc<DeviceFolders> {
    Arc::new(DeviceFolders::new(home.to_path_buf()).with_cloner(cloner))
}

async fn local(home: &Path) -> (UiHarness, WsStream) {
    local_with(folders(home)).await
}

async fn local_with(folders: Arc<DeviceFolders>) -> (UiHarness, WsStream) {
    let harness = serve_ui_with(
        "secret",
        Arc::new(FakeConnector::new()),
        RemoteOptions {
            folders: Some(folders),
            ..RemoteOptions::default()
        },
    )
    .await;
    let mut ws = connect(&harness.url).await;
    send_client(&mut ws, &hello_message("secret", "test")).await;
    expect_welcome(&mut ws).await;
    (harness, ws)
}

async fn run(ws: &mut WsStream, id: u32, command: Command) -> Outcome {
    send_request(ws, RequestId(id), command).await;
    expect_success(ws, RequestId(id)).await
}

fn failure_of(outcome: Outcome) -> kas_protocol::ApiError {
    match outcome {
        Outcome::Failure { error } => error,
        Outcome::Success { .. } => panic!("expected a failure"),
    }
}

fn home() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("tmp");
    let home = dir.path().join("home").canonicalize_or_create();
    (dir, home)
}

trait Create {
    fn canonicalize_or_create(self) -> PathBuf;
}

impl Create for PathBuf {
    fn canonicalize_or_create(self) -> PathBuf {
        std::fs::create_dir_all(&self).expect("create");
        self.canonicalize().expect("canonical")
    }
}

#[tokio::test]
async fn browse_lists_only_folders_inside_the_roots() {
    let (dir, home) = home();
    std::fs::create_dir_all(home.join("app/.git")).expect("repo");
    std::fs::create_dir(home.join("notes")).expect("dir");
    std::fs::write(home.join("secret.txt"), "x").expect("file");
    let (_harness, mut ws) = local(&home).await;
    match run(&mut ws, 1, Command::BrowseDirs { path: None }).await {
        Outcome::Success {
            output: CommandOutput::DirListing {
                entries, parent, ..
            },
        } => {
            let rows: Vec<_> = entries
                .iter()
                .map(|e| (e.name.as_str(), e.is_git))
                .collect();
            assert_eq!(rows, [("app", true), ("notes", false)]);
            assert!(parent.is_none(), "home's parent is outside the roots");
        }
        other => panic!("unexpected {other:?}"),
    }
    let escape = format!("{}/notes/../..", home.display());
    for (id, path) in [
        (2, escape),
        (3, dir.path().display().to_string()),
        (4, "relative".to_owned()),
    ] {
        let error = failure_of(run(&mut ws, id, Command::BrowseDirs { path: Some(path) }).await);
        assert_eq!(error.code, ErrorCode::BadRequest);
    }
}

#[cfg(unix)]
#[tokio::test]
async fn browse_refuses_a_symlink_that_leaves_the_roots() {
    let (dir, home) = home();
    let outside = dir.path().join("outside");
    std::fs::create_dir(&outside).expect("outside");
    std::os::unix::fs::symlink(&outside, home.join("link")).expect("link");
    let (_harness, mut ws) = local(&home).await;
    let path = Some(home.join("link").display().to_string());
    failure_of(run(&mut ws, 1, Command::BrowseDirs { path }).await);
}

#[tokio::test]
async fn view_only_devices_may_browse() {
    let (_dir, home) = home();
    std::fs::create_dir(home.join("a")).expect("a");
    let harness = serve_remote_with(None, Some(folders(&home))).await;
    let keys = client(1);
    paired(&harness, &keys, Domain::ViewOnly).await;
    let mut opened = device_connect(&harness, &keys, daemon_key())
        .await
        .expect("open");
    let outcome = run(&mut opened.ws, 1, Command::BrowseDirs { path: None }).await;
    assert!(matches!(
        outcome,
        Outcome::Success {
            output: CommandOutput::DirListing { .. }
        }
    ));
}

#[tokio::test]
async fn clone_passes_url_and_target_to_the_cloner_and_reports_git_errors() {
    let (dir, home) = home();
    let cloner = Arc::new(FakeRepoCloner::new());
    let (_harness, mut ws) = local_with(folders_with(&home, Arc::clone(&cloner))).await;
    let url = "https://git.example.invalid/acme/app.git".to_owned();
    let into = home.join("work/copy");
    let result = run(
        &mut ws,
        1,
        Command::CloneRepo {
            url: url.clone(),
            into: into.display().to_string(),
        },
    )
    .await;
    match result {
        Outcome::Success {
            output: CommandOutput::ClonedRepo { path },
        } => assert_eq!(PathBuf::from(path), into),
        other => panic!("unexpected {other:?}"),
    }
    assert_eq!(cloner.calls(), vec![(url.clone(), into)]);

    cloner.fail_with("fatal: repository not found");
    let error = failure_of(
        run(
            &mut ws,
            2,
            Command::CloneRepo {
                url: url.clone(),
                into: home.join("work/other").display().to_string(),
            },
        )
        .await,
    );
    assert!(
        error.message.contains("repository not found"),
        "{}",
        error.message
    );

    let outside = dir.path().join("elsewhere");
    let error = failure_of(
        run(
            &mut ws,
            3,
            Command::CloneRepo {
                url,
                into: outside.display().to_string(),
            },
        )
        .await,
    );
    assert_eq!(error.code, ErrorCode::BadRequest);
    assert_eq!(
        cloner.calls().len(),
        2,
        "an outside target never reaches the cloner"
    );
}

#[tokio::test]
async fn create_dir_answers_with_the_new_folder_and_view_only_devices_may_not() {
    let (_dir, home) = home();
    let create = |name: &str| Command::CreateDir {
        parent: home.display().to_string(),
        name: name.to_owned(),
    };
    let harness = serve_remote_with(None, Some(folders(&home))).await;
    let (viewer, full) = (client(1), client(2));
    paired(&harness, &viewer, Domain::ViewOnly).await;
    paired(&harness, &full, Domain::Full).await;

    let mut view = device_connect(&harness, &viewer, daemon_key())
        .await
        .expect("open");
    let error = failure_of(run(&mut view.ws, 1, create("app")).await);
    assert_eq!(error.code, ErrorCode::Forbidden);
    assert!(!home.join("app").exists());

    let mut opened = device_connect(&harness, &full, daemon_key())
        .await
        .expect("open");
    match run(&mut opened.ws, 1, create("app")).await {
        Outcome::Success {
            output:
                CommandOutput::DirListing {
                    path,
                    parent,
                    entries,
                },
        } => {
            assert_eq!(PathBuf::from(path), home.join("app"));
            assert_eq!(parent.map(PathBuf::from), Some(home.clone()));
            assert_eq!(entries, []);
        }
        other => panic!("unexpected {other:?}"),
    }
    let error = failure_of(run(&mut opened.ws, 2, create("app")).await);
    assert_eq!(error.code, ErrorCode::BadRequest);
    assert!(
        error.message.contains("already exists"),
        "{}",
        error.message
    );
}
