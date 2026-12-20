//! Project scope and secret-value redaction for changeset wire commands.

use super::changesets_helpers::*;
use super::*;
use kas_protocol::{Command, ErrorCode, Outcome, RequestId};

#[tokio::test]
async fn changeset_id_from_another_project_is_not_found() {
    let (mut ws, _harness, git, agent) = connect_with_idle_agent("changesets-scope").await;
    let _ = git;
    let changeset = propose_indexing(&mut ws, agent.project_id.clone(), RequestId(221)).await;
    let (_other_git, other) = create_other_project(&mut ws, RequestId(222)).await;

    send_request(
        &mut ws,
        RequestId(223),
        Command::GetChangeset {
            project: other.clone(),
            id: changeset.id.clone(),
        },
    )
    .await;
    assert_not_found(&mut ws, RequestId(223)).await;

    send_request(
        &mut ws,
        RequestId(224),
        Command::ApproveChange {
            project: other,
            id: changeset.id,
            index: Some(0),
        },
    )
    .await;
    assert_not_found(&mut ws, RequestId(224)).await;
}

#[tokio::test]
async fn import_changeset_output_omits_secret_values() {
    let (mut ws, harness, git, agent) = connect_with_idle_agent("changesets-redact").await;
    let _ = git;
    let project = listed_project(&mut ws, RequestId(220)).await;
    let repo = project.repos[0].id.clone();
    plant_env(&harness, std::path::Path::new(&project.repos[0].path));
    send_request(
        &mut ws,
        RequestId(225),
        Command::ProposeChanges {
            project: agent.project_id,
            reason: "keys".into(),
            items: vec![import_item(repo)],
        },
    )
    .await;
    let imported = expect_success(&mut ws, RequestId(225)).await;
    assert_no_value_key(&serde_json::to_value(&imported).expect("json"));
    let changeset = changeset_out(imported);
    assert!(
        !serde_json::to_string(&changeset)
            .expect("text")
            .contains("secret-value")
    );
}

async fn propose_indexing(
    ws: &mut kas_server::testing::WsStream,
    project: kas_protocol::ProjectId,
    id: RequestId,
) -> kas_protocol::ChangesetDto {
    send_request(
        ws,
        id,
        Command::ProposeChanges {
            project,
            reason: "scope".into(),
            items: vec![kas_protocol::ChangeKindDto::StartIndexing],
        },
    )
    .await;
    changeset_out(expect_success(ws, id).await)
}

async fn create_other_project(
    ws: &mut kas_server::testing::WsStream,
    id: RequestId,
) -> (tempfile::TempDir, kas_protocol::ProjectId) {
    let other_git = make_git_dir();
    send_request(
        ws,
        id,
        Command::CreateProject {
            name: "Other".into(),
            path: other_git.path().to_string_lossy().into_owned(),
            description: None,
            icon: None,
        },
    )
    .await;
    (other_git, expect_project_response(ws, id).await)
}

async fn assert_not_found(ws: &mut kas_server::testing::WsStream, id: RequestId) {
    let Outcome::Failure { error } = expect_success(ws, id).await else {
        panic!("expected failure");
    };
    assert_eq!(error.code, ErrorCode::NotFound);
}
