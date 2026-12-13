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
