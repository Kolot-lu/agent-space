//! The `.env`, `.env.local`, `.env.test`, `.env.example` set: each real file is offered.

use kas_protocol::{
    ChangeKindDto, ChangesetDto, ChangesetId, Command, CommandOutput, ItemStatusDto,
    OnboardingEnvSkipReasonDto, OnboardingFindingsDto, ProjectId, SecretNameViewDto,
    SettingsSectionDto,
};

/// Placeholder values planted in the env files; none may reach the UI, MCP or SQLite.
pub(crate) const ENV_SECRETS: [&str; 4] = [
    "fake-env-default-31",
    "fake-env-local-32",
    "fake-env-test-33",
    "fake-env-shared-34",
];

/// Plants a git repo with the four env files and a Rust manifest.
pub(crate) fn plant_env_files(root: &std::path::Path) {
    let files = [
        (
            "Cargo.toml",
            "[package]\nname = \"env-app\"\nversion = \"0.1.0\"\n",
        ),
        (
            ".env",
            "SHARED_KEY=fake-env-shared-34\nDEFAULT_KEY=fake-env-default-31\n",
        ),
        (
            ".env.local",
            "SHARED_KEY=fake-env-shared-34\nLOCAL_KEY=fake-env-local-32\n",
        ),
        (
            ".env.test",
            "SHARED_KEY=fake-env-shared-34\nTEST_KEY=fake-env-test-33\n",
        ),
        (".env.example", "SHARED_KEY=\nDEFAULT_KEY=\n"),
    ];
    for (name, text) in files {
        std::fs::write(root.join(name), text).expect("plant env fixture");
    }
}

/// Pending imports of `sheet` as `(file, env, sorted key names)`.
fn pending_imports(sheet: &ChangesetDto) -> Vec<(String, String, Vec<String>)> {
    let mut imports: Vec<_> = sheet
        .items
        .iter()
        .filter(|item| item.status == ItemStatusDto::Pending)
        .filter_map(|item| match &item.kind {
            ChangeKindDto::ImportSecrets {
                relative,
                env,
                items,
                ..
            } => {
                let mut keys: Vec<String> = items.iter().map(|key| key.name.clone()).collect();
                keys.sort();
                Some((relative.clone(), env.clone(), keys))
            }
            _ => None,
        })
        .collect();
    imports.sort();
    imports
}

fn expected_imports() -> Vec<(String, String, Vec<String>)> {
    let row = |file: &str, env: &str, own: &str| {
        let mut keys = vec![own.to_owned(), "SHARED_KEY".to_owned()];
        keys.sort();
        (file.to_owned(), env.to_owned(), keys)
    };
    vec![
        row(".env", "default", "DEFAULT_KEY"),
        row(".env.local", "local", "LOCAL_KEY"),
        row(".env.test", "test", "TEST_KEY"),
    ]
}

fn assert_example_skipped(findings: &OnboardingFindingsDto) {
    let files = &findings.repos[0].env_files;
    assert_eq!(files.len(), 4, "{files:?}");
    for file in files {
        if file.path == ".env.example" {
            assert!(!file.offered);
            assert_eq!(file.skip_reason, Some(OnboardingEnvSkipReasonDto::Example));
        } else {
            assert!(file.offered, "{file:?}");
            assert_eq!(file.skip_reason, None);
        }
    }
}

/// The automatic run and the run the onboarding screen starts both offer the three real
/// files as pending imports, and both skip `.env.example` with a reason.
pub(crate) async fn assert_env_offers(ui: &mut crate::common::SeenUi, project: &ProjectId) {
    let auto_id = crate::common::wait_auto_run(ui, project).await;
    let auto = crate::common::load_sheet(ui, project, &auto_id, 2).await;
    assert_eq!(pending_imports(&auto), expected_imports());
    let findings = onboard_now(ui, project, 3).await;
    assert_example_skipped(&findings);
    let screen = crate::common::load_sheet(ui, project, &findings.id, 4).await;
    assert_eq!(pending_imports(&screen), expected_imports());
    approve_and_list(ui, project, findings.id).await;
}

/// Approving the screen's sheet imports every key of the three files into its environment.
async fn approve_and_list(ui: &mut crate::common::SeenUi, project: &ProjectId, id: ChangesetId) {
    let approved = match ui
        .request(
            5,
            Command::ApproveChange {
                project: project.clone(),
                id,
                index: None,
            },
        )
        .await
    {
        CommandOutput::Changeset { changeset } => changeset,
        other => panic!("expected Changeset, got {other:?}"),
    };
    assert_eq!(pending_imports(&approved), Vec::new());
    let mut stored: Vec<(String, String)> = stored_secrets(ui, project, 6)
        .await
        .into_iter()
        .map(|secret| (secret.env, secret.name))
        .collect();
    stored.sort();
    let mut expected: Vec<(String, String)> = expected_imports()
        .into_iter()
        .flat_map(|(_, env, keys)| keys.into_iter().map(move |key| (env.clone(), key)))
        .collect();
    expected.sort();
    assert_eq!(stored, expected);
    ui.drain_quiet().await;
}

/// Runs onboarding the way the onboarding screen does and returns its findings.
pub(crate) async fn onboard_now(
    ui: &mut crate::common::SeenUi,
    project: &ProjectId,
    request: u32,
) -> OnboardingFindingsDto {
    let command = Command::OnboardProject {
        project: project.clone(),
    };
    match ui.request(request, command).await {
        CommandOutput::Onboarding { findings } => findings,
        other => panic!("expected Onboarding, got {other:?}"),
    }
}

/// Secret metadata from the project settings screen.
pub(crate) async fn stored_secrets(
    ui: &mut crate::common::SeenUi,
    project: &ProjectId,
    request: u32,
) -> Vec<SecretNameViewDto> {
    let command = Command::GetProjectSettings {
        project: project.clone(),
        section: Some(SettingsSectionDto::Secrets),
    };
    match ui.request(request, command).await {
        CommandOutput::ProjectSettings { settings } => settings.secrets.expect("secrets"),
        other => panic!("expected ProjectSettings, got {other:?}"),
    }
}
