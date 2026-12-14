use super::*;
use kas_server::testing::expect_project_response;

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

#[tokio::test]
async fn isolation_switch_and_first_commit_commands() {
    let (mut ws, _harness) = connect_welcomed("secret").await;

    let born = tempfile::tempdir().expect("born");
    write_bare_git_dir(born.path(), "main");
    kas_app::testing::mark_bare_git_committed(born.path(), "main");
    send_request(
        &mut ws,
        RequestId(10),
        Command::CreateProject {
            name: "Iso".into(),
            path: born.path().to_string_lossy().into_owned(),
            description: None,
            icon: None,
        },
    )
    .await;
    let iso_id = expect_project_response(&mut ws, RequestId(10)).await;
    send_request(
        &mut ws,
        RequestId(11),
        Command::SetProjectIsolation {
            id: iso_id,
            isolation: kas_protocol::IsolationMode::Worktrees,
        },
    )
    .await;
    match expect_success(&mut ws, RequestId(11)).await {
        Outcome::Success {
            output: CommandOutput::Project { project },
        } => assert_eq!(project.isolation, kas_protocol::IsolationMode::Worktrees),
        other => panic!("set isolation: {other:?}"),
    }

    let unborn = make_git_dir();
    send_request(
        &mut ws,
        RequestId(20),
        Command::CreateProject {
            name: "First".into(),
            path: unborn.path().to_string_lossy().into_owned(),
            description: None,
            icon: None,
        },
    )
    .await;
    let first_id = expect_project_response(&mut ws, RequestId(20)).await;
    send_request(&mut ws, RequestId(21), Command::ListProjects).await;
    let repo = match expect_success(&mut ws, RequestId(21)).await {
        Outcome::Success {
            output: CommandOutput::Projects { projects },
        } => projects
            .into_iter()
            .find(|project| project.id == first_id)
            .expect("listed")
            .repos
            .into_iter()
            .next()
            .expect("repo"),
        other => panic!("list: {other:?}"),
    };
    send_request(
        &mut ws,
        RequestId(22),
        Command::CreateFirstCommit {
            id: first_id,
            repo: repo.id,
        },
    )
    .await;
    match expect_success(&mut ws, RequestId(22)).await {
        Outcome::Success {
            output: CommandOutput::Project { project },
        } => assert_eq!(project.name, "First"),
        other => panic!("first commit: {other:?}"),
    }
}
