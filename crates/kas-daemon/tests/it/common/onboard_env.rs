//! The `.env`, `.env.local`, `.env.test`, `.env.example` set: listed by name, never read.

use kas_protocol::{
    Command, CommandOutput, OnboardingFindingsDto, ProjectId, SecretNameViewDto, SettingsSectionDto,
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

fn assert_listed_by_name(findings: &OnboardingFindingsDto) {
    let files = &findings.repos[0].env_files;
    let mut paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(paths, [".env", ".env.example", ".env.local", ".env.test"]);
    for file in files {
        assert!(!file.offered, "{file:?}");
        assert_eq!(file.skip_reason, None);
        assert!(
            file.keys.is_empty() && file.empty_keys.is_empty(),
            "{file:?}"
        );
    }
}

/// The automatic run and the run the onboarding screen starts list the four files by name,
/// propose no import and store no secret.
pub(crate) async fn assert_env_files_listed(ui: &mut crate::common::SeenUi, project: &ProjectId) {
    let auto_id = crate::common::wait_auto_run(ui, project).await;
    let auto = crate::common::load_sheet(ui, project, &auto_id, 2).await;
    assert!(!crate::common::has_import(&auto));
    let findings = onboard_now(ui, project, 3).await;
    assert_listed_by_name(&findings);
    let screen = crate::common::load_sheet(ui, project, &findings.id, 4).await;
    assert!(!crate::common::has_import(&screen));
    crate::common::assert_no_secrets_stored(ui, project).await;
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
