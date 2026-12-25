//! Automatic onboarding after `CreateProject` and `GetOnboardingStatus`.

use super::changesets_helpers::{changeset_out, findings_with_env};
use super::*;
use kas_protocol::{ChangeKindDto, Command, CommandOutput, Outcome, RequestId};
use std::time::Duration;

async fn status(
    ws: &mut kas_server::testing::WsStream,
    project: &kas_protocol::ProjectId,
    id: RequestId,
) -> Option<kas_protocol::OnboardingRunDto> {
    send_request(
        ws,
        id,
        Command::GetOnboardingStatus {
            project: project.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::OnboardingStatus { last },
    } = expect_success(ws, id).await
    else {
        panic!("expected OnboardingStatus");
    };
    last
}

#[tokio::test]
async fn create_project_onboards_in_the_background_and_reports_the_last_run() {
    let (mut ws, harness) = connect_welcomed("onboard-auto").await;
    let git = make_git_dir();
    let root = std::fs::canonicalize(git.path()).expect("canonical");
    harness
        .repo_detector
        .insert(root.clone(), findings_with_env(&root));
    let project = create_project(
        &mut ws,
        "AutoOnboard",
        git.path().to_string_lossy().into_owned(),
    )
    .await;
    let mut last = None;
    for n in 0..50_u32 {
        last = status(&mut ws, &project, RequestId(300 + n)).await;
        if last.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let run = last.expect("automatic onboarding ran");
    send_request(
        &mut ws,
        RequestId(360),
        Command::GetChangeset {
            project: project.clone(),
            id: run.changeset.clone(),
        },
    )
    .await;
    let sheet = changeset_out(expect_success(&mut ws, RequestId(360)).await);
    assert!(sheet.reason.contains("automatically"));
    assert!(
        !sheet
            .items
            .iter()
            .any(|item| matches!(item.kind, ChangeKindDto::ImportSecrets { .. })),
        "onboarding never proposes a .env import"
    );
}

#[tokio::test]
async fn status_is_empty_before_any_run() {
    let (mut ws, _harness) = connect_welcomed("onboard-none").await;
    let dir = tempfile::tempdir().expect("plain folder");
    let project = create_project(
        &mut ws,
        "NoRepos",
        dir.path().to_string_lossy().into_owned(),
    )
    .await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(status(&mut ws, &project, RequestId(370)).await, None);
}
