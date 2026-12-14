use super::*;

#[tokio::test]
async fn rejects_bad_token() {
    let harness = serve("secret").await;
    let mut ws = connect(&harness.url).await;
    send_client(&mut ws, &hello("wrong", PROTOCOL_VERSION)).await;
    assert_rejected(&mut ws, ErrorCode::Unauthorized).await;
}

#[tokio::test]
async fn rejects_bad_version() {
    let harness = serve("secret").await;
    let mut ws = connect(&harness.url).await;
    send_client(&mut ws, &hello("secret", PROTOCOL_VERSION + 1)).await;
    assert_rejected(&mut ws, ErrorCode::VersionMismatch).await;
}

#[tokio::test]
async fn hello_create_list_and_event_push() {
    let harness = serve("secret").await;
    let mut ws = connect(&harness.url).await;
    send_client(&mut ws, &hello("secret", PROTOCOL_VERSION)).await;
    match recv_server(&mut ws).await {
        ServerMessage::Welcome {
            protocol_version,
            daemon_version,
        } => {
            assert_eq!(protocol_version, PROTOCOL_VERSION);
            assert_ne!(daemon_version, "");
        }
        other => panic!("expected welcome, got {other:?}"),
    }

    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let result =
        create_project_and_await_list(&mut ws, "Demo", path, RequestId(1), RequestId(2), true)
            .await;
    assert!(
        result.listed,
        "ListProjects should contain the created project"
    );
    assert!(
        result.saw_project_saved,
        "expected ProjectSaved push after CreateProject"
    );
}

#[tokio::test]
async fn inspect_and_create_plain_folder() {
    let harness = serve("secret").await;
    let mut ws = connect(&harness.url).await;
    send_client(&mut ws, &hello("secret", PROTOCOL_VERSION)).await;
    expect_welcome(&mut ws).await;

    let plain = tempfile::tempdir().expect("plain");
    let path = plain.path().to_string_lossy().into_owned();
    send_request(
        &mut ws,
        RequestId(1),
        Command::InspectFolder { path: path.clone() },
    )
    .await;
    match expect_success(&mut ws, RequestId(1)).await {
        Outcome::Success {
            output: CommandOutput::FolderScan { scan },
        } => {
            assert!(!scan.root_is_repo);
            assert_eq!(scan.repos.len(), 0);
        }
        other => panic!("expected FolderScan, got {other:?}"),
    }

    send_request(
        &mut ws,
        RequestId(2),
        Command::CreateProject {
            name: "Docs".into(),
            path,
            description: None,
            icon: None,
        },
    )
    .await;
    match expect_success(&mut ws, RequestId(2)).await {
        Outcome::Success {
            output: CommandOutput::Project { project },
        } => {
            assert_eq!(project.name, "Docs");
            assert_eq!(project.repos.len(), 0);
            assert_eq!(project.isolation, kas_protocol::IsolationMode::InPlace);
            assert_eq!(project.icon, kas_protocol::ProjectIcon::Monogram);
        }
        other => panic!("expected Project, got {other:?}"),
    }
}
