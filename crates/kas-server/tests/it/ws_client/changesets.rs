//! `/ui` changeset list, get, propose, approve, reject, retry, undo and onboard.

use super::changesets_helpers::*;
use super::*;
use kas_protocol::{ChangeKindDto, Command, CommandOutput, ItemStatusDto, Outcome, RequestId};
use std::path::PathBuf;

#[tokio::test]
async fn changeset_commands_round_trip_user_propose_applies_sensitive() {
    let (mut ws, _harness, git, agent) = connect_with_idle_agent("changesets-wire").await;
    let _ = git;

    send_request(
        &mut ws,
        RequestId(201),
        Command::ProposeChanges {
            project: agent.project_id.clone(),
            reason: "clear backend model".into(),
            items: vec![role_item()],
        },
    )
    .await;
    let proposed = changeset_out(expect_success(&mut ws, RequestId(201)).await);
    assert_eq!(proposed.items[0].status, ItemStatusDto::Applied);
    let sheet_id = proposed.id.clone();

    send_request(
        &mut ws,
        RequestId(202),
        Command::ListChangesets {
            project: agent.project_id.clone(),
            open_only: false,
            limit: 10,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Changesets { changesets },
    } = expect_success(&mut ws, RequestId(202)).await
    else {
        panic!("expected Changesets");
    };
    assert_eq!(changesets.len(), 1);

    send_request(
        &mut ws,
        RequestId(203),
        Command::GetChangeset {
            project: agent.project_id.clone(),
            id: sheet_id.clone(),
        },
    )
    .await;
    let got = changeset_out(expect_success(&mut ws, RequestId(203)).await);
    assert_eq!(got.id, sheet_id);

    send_request(
        &mut ws,
        RequestId(204),
        Command::UndoChange {
            project: agent.project_id.clone(),
            id: sheet_id,
            index: None,
        },
    )
    .await;
    let undone = changeset_out(expect_success(&mut ws, RequestId(204)).await);
    assert_eq!(undone.items[0].status, ItemStatusDto::Undone);
}

async fn onboard(
    ws: &mut kas_server::testing::WsStream,
    harness: &UiHarness,
    project: kas_protocol::ProjectId,
    id: RequestId,
) -> kas_protocol::OnboardingFindingsDto {
    let listed = listed_project(ws, RequestId(id.0.wrapping_add(100))).await;
    let root = PathBuf::from(&listed.repos.first().expect("repo").path);
    harness
        .repo_detector
        .insert(root.clone(), findings_with_env(&root));
    send_request(ws, id, Command::OnboardProject { project }).await;
    let Outcome::Success {
        output: CommandOutput::Onboarding { findings },
    } = expect_success(ws, id).await
    else {
        panic!("expected Onboarding");
    };
    findings
}

#[tokio::test]
async fn onboard_and_get_findings() {
    let (mut ws, harness, git, agent) = connect_with_idle_agent("changesets-onboard").await;
    let findings = onboard(&mut ws, &harness, agent.project_id.clone(), RequestId(211)).await;
    let _ = git;
    assert_eq!(findings.repos.len(), 1);
    let env_file = &findings.repos[0].env_files[0];
    assert_eq!(env_file.path, ".env");
    assert!(env_file.keys.is_empty(), "key names are not kept");
    assert!(!env_file.offered);
    send_request(
        &mut ws,
        RequestId(213),
        Command::GetProjectSettings {
            project: agent.project_id.clone(),
            section: None,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::ProjectSettings { settings },
    } = expect_success(&mut ws, RequestId(213)).await
    else {
        panic!("expected ProjectSettings");
    };
    assert!(settings.repos.is_some());
    send_request(
        &mut ws,
        RequestId(212),
        Command::GetOnboardingFindings {
            project: agent.project_id.clone(),
            id: findings.id.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::OnboardingFindings { findings: stored },
    } = expect_success(&mut ws, RequestId(212)).await
    else {
        panic!("expected OnboardingFindings");
    };
    assert_eq!(stored.id, findings.id);
}

#[tokio::test]
async fn new_import_items_are_refused_and_onboarding_offers_none() {
    let (mut ws, harness, git, agent) = connect_with_idle_agent("changesets-import").await;
    let _ = git;
    let project = listed_project(&mut ws, RequestId(220)).await;
    send_request(
        &mut ws,
        RequestId(221),
        Command::ProposeChanges {
            project: agent.project_id.clone(),
            reason: "keys".into(),
            items: vec![import_item(project.repos[0].id.clone())],
        },
    )
    .await;
    expect_failure_code(&mut ws, RequestId(221), kas_protocol::ErrorCode::BadRequest).await;
    let findings = onboard(&mut ws, &harness, agent.project_id.clone(), RequestId(230)).await;
    send_request(
        &mut ws,
        RequestId(231),
        Command::GetChangeset {
            project: agent.project_id.clone(),
            id: findings.id,
        },
    )
    .await;
    let sheet = changeset_out(expect_success(&mut ws, RequestId(231)).await);
    assert!(
        !sheet
            .items
            .iter()
            .any(|item| matches!(item.kind, ChangeKindDto::ImportSecrets { .. }))
    );
}
