//! `/ui` git setup: detect, install, save the commit identity.

use super::FakeConnector;
use kas_app::testing::FakeGitSetup;
use kas_protocol::{
    ClientMessage, Command, CommandOutput, ErrorCode, GitInstallDto, GitSetupDto, Outcome,
    RequestId,
};
use kas_server::DeviceFolders;
use kas_server::testing::{
    RemoteOptions, WsStream, connect, expect_success, expect_welcome, hello_message, send_client,
    send_request, serve_ui_with,
};
use std::sync::Arc;

async fn run(ws: &mut WsStream, id: u32, command: Command) -> Outcome {
    send_request(ws, RequestId(id), command).await;
    expect_success(ws, RequestId(id)).await
}

fn setup_of(outcome: Outcome) -> GitSetupDto {
    match outcome {
        Outcome::Success {
            output: CommandOutput::GitSetup { setup },
        } => setup,
        other => panic!("expected GitSetup, got {other:?}"),
    }
}

#[tokio::test]
async fn git_setup_installs_and_saves_the_identity() {
    let folders = DeviceFolders::new(std::env::temp_dir().join("kas-no-home"))
        .with_git_setup(Arc::new(FakeGitSetup::missing()));
    let harness = serve_ui_with(
        "secret",
        Arc::new(FakeConnector::new()),
        RemoteOptions {
            folders: Some(Arc::new(folders)),
            ..RemoteOptions::default()
        },
    )
    .await;
    let mut ws = connect(&harness.url).await;
    let hello: ClientMessage = hello_message("secret", "test");
    send_client(&mut ws, &hello).await;
    expect_welcome(&mut ws).await;

    let before = setup_of(run(&mut ws, 2, Command::GetGitSetup).await);
    assert!(!before.installed);
    assert_eq!(before.install, GitInstallDto::Installer);

    let installed = setup_of(run(&mut ws, 3, Command::InstallGit).await);
    assert!(installed.installed);
    assert_eq!(installed.name, None);

    let bad = run(
        &mut ws,
        4,
        Command::SetGitIdentity {
            name: "Dev".into(),
            email: "nope".into(),
        },
    )
    .await;
    let Outcome::Failure { error } = bad else {
        panic!("expected a validation failure");
    };
    assert_eq!(error.code, ErrorCode::BadRequest);

    let saved = setup_of(
        run(
            &mut ws,
            5,
            Command::SetGitIdentity {
                name: "Dev".into(),
                email: "dev@example.com".into(),
            },
        )
        .await,
    );
    assert_eq!(saved.name.as_deref(), Some("Dev"));
    assert_eq!(saved.email.as_deref(), Some("dev@example.com"));
    assert_eq!(setup_of(run(&mut ws, 6, Command::GetGitSetup).await), saved);
}
