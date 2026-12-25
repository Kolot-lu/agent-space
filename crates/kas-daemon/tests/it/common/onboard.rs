//! Fixture repo and scenario steps for the daemon onboarding end-to-end test.

use kas_protocol::{
    ChangeKindDto, ChangesetDto, ChangesetId, Command, CommandOutput, ItemStatusDto, ProjectId,
    RecordStatus, SettingsSectionDto,
};
use serde_json::json;

pub(crate) const UI_TOKEN: &str = "ui-token";
pub(crate) const USER_MARKER: &str = "onboard-e2e-user";
pub(crate) const DB_PASSWORD: &str = "fake-onboard-db-pass-91";
pub(crate) const API_TOKEN: &str = "fake-onboard-api-token-17";
pub(crate) const SECRETS: [&str; 2] = [DB_PASSWORD, API_TOKEN];

pub(crate) struct Boot {
    pub(crate) data: tempfile::TempDir,
    pub(crate) _git: tempfile::TempDir,
    pub(crate) relay: crate::common::RelayServer,
    pub(crate) ui: crate::common::SeenUi,
    pub(crate) project: ProjectId,
    pub(crate) token: String,
}

fn changeset_of(output: CommandOutput) -> ChangesetDto {
    match output {
        CommandOutput::Changeset { changeset } => changeset,
        other => panic!("expected Changeset, got {other:?}"),
    }
}

fn import_keys(sheet: &ChangesetDto) -> (ItemStatusDto, Vec<String>) {
    let imports: Vec<_> = sheet
        .items
        .iter()
        .filter(|item| matches!(item.kind, ChangeKindDto::ImportSecrets { .. }))
        .collect();
    assert_eq!(imports.len(), 1);
    match &imports[0].kind {
        ChangeKindDto::ImportSecrets {
            items, relative, ..
        } => {
            assert_eq!(relative, ".env");
            (
                imports[0].status,
                items.iter().map(|entry| entry.name.clone()).collect(),
            )
        }
        other => panic!("expected import, got {other:?}"),
    }
}

fn propose_stacks() -> serde_json::Value {
    json!({
        "reason": "match the scanned stacks",
        "items": [
            {"type":"set_role_model","role":"backend","choice":{"provider":"fake","model":"fake-model","reasoning_effort":null}},
            {"type":"set_role_model","role":"frontend","choice":{"provider":"fake","model":"fake-model","reasoning_effort":null}},
            {"type":"propose_rule","input":{"title":"Run the package tests first","body":"Run the package tests first","scope":{"type":"project"},"tags":[],"reason":null}}
        ]
    })
}

pub(crate) async fn boot() -> Boot {
    boot_with(crate::common::plant_onboard_fixture).await
}

/// Boots the relay and opens a project on a git dir planted by `plant`.
pub(crate) async fn boot_with(plant: fn(&std::path::Path)) -> Boot {
    let data = tempfile::tempdir().expect("data dir");
    let git = crate::common::make_git_dir();
    plant(git.path());
    let script_path = data.path().join("onboard-script.json");
    crate::common::write_coordinator_mcp_script(&script_path, USER_MARKER);
    let relay =
        crate::common::start_relay_server(data.path().to_path_buf(), UI_TOKEN, script_path).await;
    let mut ui = crate::common::SeenUi::connect(relay.addr, UI_TOKEN).await;
    let (project, token) = ui
        .open_demo_project(&git.path().to_string_lossy(), USER_MARKER)
        .await;
    Boot {
        data,
        _git: git,
        relay,
        ui,
        project,
        token,
    }
}

/// Waits for the run that starts after project creation and returns its changeset id.
pub(crate) async fn wait_auto_run(
    ui: &mut crate::common::SeenUi,
    project: &ProjectId,
) -> ChangesetId {
    for attempt in 0..100_u32 {
        let output = ui
            .request(
                100 + attempt,
                Command::GetOnboardingStatus {
                    project: project.clone(),
                },
            )
            .await;
        match output {
            CommandOutput::OnboardingStatus { last: Some(run) } => return run.changeset,
            CommandOutput::OnboardingStatus { last: None } => {
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
            other => panic!("expected OnboardingStatus, got {other:?}"),
        }
    }
    panic!("automatic onboarding did not run");
}

pub(crate) async fn load_sheet(
    ui: &mut crate::common::SeenUi,
    project: &ProjectId,
    id: &ChangesetId,
    request: u32,
) -> ChangesetDto {
    changeset_of(
        ui.request(
            request,
            Command::GetChangeset {
                project: project.clone(),
                id: id.clone(),
            },
        )
        .await,
    )
}

fn applied_rules(sheet: &ChangesetDto) -> usize {
    sheet
        .items
        .iter()
        .filter(|item| {
            matches!(item.kind, ChangeKindDto::ProposeRule { .. })
                && item.status == ItemStatusDto::Applied
        })
        .count()
}

/// The automatic run proposes the rules and the import; a manual re-run adds no rules but
/// offers the import again, so the sheet the onboarding screen opens lists it.
/// Returns the automatic and the manual changeset ids.
pub(crate) async fn assert_scan(
    ui: &mut crate::common::SeenUi,
    project: &ProjectId,
) -> (ChangesetId, ChangesetId) {
    let auto_id = wait_auto_run(ui, project).await;
    let auto = load_sheet(ui, project, &auto_id, 2).await;
    assert!(auto.reason.contains("automatically"));
    assert!(matches!(auto.items[0].kind, ChangeKindDto::StartIndexing));
    assert_eq!(auto.items[0].status, ItemStatusDto::Applied);
    assert_eq!(applied_rules(&auto), 2);
    let (status, mut keys) = import_keys(&auto);
    assert_eq!(status, ItemStatusDto::Pending);
    keys.sort();
    assert_eq!(keys, ["API_TOKEN", "DB_PASSWORD"]);
    let findings = crate::common::onboard_now(ui, project, 3).await;
    let sheet = load_sheet(ui, project, &findings.id, 4).await;
    assert!(matches!(sheet.items[0].kind, ChangeKindDto::StartIndexing));
    assert_eq!(applied_rules(&sheet), 0);
    assert_eq!(import_keys(&sheet).0, ItemStatusDto::Pending);
    match ui
        .request(
            5,
            Command::ListRules {
                project_id: project.clone(),
                statuses: vec![RecordStatus::Proposed],
                tag: None,
                scope: None,
            },
        )
        .await
    {
        CommandOutput::Rules { rules } => assert_eq!(rules.len(), 2),
        other => panic!("expected Rules, got {other:?}"),
    }
    (auto_id, findings.id)
}

pub(crate) async fn assert_note(
    ui: &mut crate::common::SeenUi,
    project: &ProjectId,
    sheet_id: &ChangesetId,
) {
    let messages = match ui
        .request(
            6,
            Command::ListMessages {
                project: project.clone(),
                limit: 20,
            },
        )
        .await
    {
        CommandOutput::Messages { messages } => messages,
        other => panic!("expected Messages, got {other:?}"),
    };
    let notes: Vec<_> = messages
        .iter()
        .filter(|message| message.body.contains("## Onboarding an existing project"))
        .collect();
    assert!(notes.iter().any(|note| {
        note.body
            .contains(&format!("get_onboarding_findings({})", sheet_id.as_str()))
    }));
}

pub(crate) async fn play_coordinator(
    router: axum::Router,
    token: &str,
    sheet_id: &str,
) -> Vec<String> {
    let findings_text = crate::common::call_tool_ok(
        router.clone(),
        token,
        "get_onboarding_findings",
        &json!({ "id": sheet_id }),
    )
    .await;
    assert!(findings_text.contains("Rust"), "{findings_text}");
    assert!(
        findings_text.contains("Node") || findings_text.contains("package.json"),
        "{findings_text}"
    );
    let proposed_text = crate::common::call_tool_ok(
        router.clone(),
        token,
        "propose_settings_change",
        &propose_stacks(),
    )
    .await;
    assert!(proposed_text.contains("0 applied") && proposed_text.contains("2 applied"));
    let (_status, refused) =
        crate::common::call_tool(router, token, "approve_change", &json!({ "id": sheet_id })).await;
    let refused_text =
        format!("{refused}{}", crate::common::tool_text(&refused)).to_ascii_lowercase();
    assert!(
        refused_text.contains("error")
            || refused_text.contains("not found")
            || refused_text.contains("unknown")
    );
    vec![findings_text, proposed_text, refused_text]
}

pub(crate) async fn approve_secrets(
    ui: &mut crate::common::SeenUi,
    project: ProjectId,
    sheet_id: ChangesetId,
) {
    let approved = changeset_of(
        ui.request(
            7,
            Command::ApproveChange {
                project: project.clone(),
                id: sheet_id,
                index: None,
            },
        )
        .await,
    );
    assert_eq!(import_keys(&approved).0, ItemStatusDto::Applied);
    let names: Vec<_> = crate::common::stored_secrets(ui, &project, 8)
        .await
        .into_iter()
        .map(|secret| secret.name)
        .collect();
    ui.drain_quiet().await;
    assert!(
        names.iter().any(|name| name == "API_TOKEN")
            && names.iter().any(|name| name == "DB_PASSWORD")
    );
}
