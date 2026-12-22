//! Export a project template, import it and apply it to a second project: no secret value
//! reaches the file, and the binding is resolved against the target project's own secret.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_protocol::{
    Command, CommandOutput, McpBindingWriteDto, McpServerWriteDto, McpTransportWriteDto, ProjectId,
    RoleFilterDto, SecretId, SecretScopeDto, SensitiveString, TemplateSourceDto,
};

const LEAK: &str = "fake-template-e2e-secret-value";
const OTHER: &str = "fake-template-e2e-other-value";
const NAME: &str = "GITHUB_PAT";

async fn create_secret(
    ui: &mut crate::common::SeenUi,
    id: u32,
    project: &ProjectId,
    value: &str,
) -> SecretId {
    let output = ui
        .request(
            id,
            Command::CreateSecret {
                project: project.clone(),
                name: NAME.into(),
                description: "token".into(),
                scope: SecretScopeDto::Project,
                env: "default".into(),
                value: SensitiveString::new(value),
                roles: None,
            },
        )
        .await;
    match output {
        CommandOutput::Secret { secret } => secret.id,
        other => panic!("expected Secret, got {other:?}"),
    }
}

async fn add_server(
    ui: &mut crate::common::SeenUi,
    id: u32,
    project: &ProjectId,
    secret: SecretId,
) {
    let input = McpServerWriteDto {
        name: "github".into(),
        transport: McpTransportWriteDto::Stdio {
            command: "example-mcp".into(),
            args: vec!["--stdio".into()],
            env: vec![
                McpBindingWriteDto {
                    name: "GITHUB_PERSONAL_ACCESS_TOKEN".into(),
                    value: None,
                    secret: Some(secret),
                },
                McpBindingWriteDto {
                    name: "LOG_LEVEL".into(),
                    value: Some(SensitiveString::new("info")),
                    secret: None,
                },
            ],
        },
        roles: RoleFilterDto::All,
    };
    let output = ui
        .request(
            id,
            Command::AddMcpServer {
                project: project.clone(),
                input,
            },
        )
        .await;
    assert!(
        matches!(output, CommandOutput::McpServer { .. }),
        "{output:?}"
    );
}

async fn preview(
    ui: &mut crate::common::SeenUi,
    id: u32,
    template: &str,
    project: &ProjectId,
) -> kas_protocol::TemplatePreviewDto {
    match ui
        .request(
            id,
            Command::PreviewTemplate {
                template: template.to_owned(),
                project: project.clone(),
            },
        )
        .await
    {
        CommandOutput::TemplatePreview { preview } => preview,
        other => panic!("expected TemplatePreview, got {other:?}"),
    }
}

#[tokio::test]
async fn exported_template_has_no_secret_values_and_rebinds_on_apply() {
    let mut boot = crate::common::boot().await;
    let source = boot.project.clone();
    let secret = create_secret(&mut boot.ui, 3, &source, LEAK).await;
    add_server(&mut boot.ui, 4, &source, secret).await;

    let out = boot.data.path().join("shared.kastemplate");
    let exported = boot
        .ui
        .request(
            5,
            Command::ExportProjectTemplate {
                project: source,
                name: "Shared setup".into(),
                description: "from the first project".into(),
                path: out.display().to_string(),
            },
        )
        .await;
    let CommandOutput::TemplateExported { path } = exported else {
        panic!("expected TemplateExported, got {exported:?}");
    };
    let bytes = std::fs::read(&path).expect("exported file");
    let text = String::from_utf8(bytes).expect("utf-8");
    assert!(!text.contains(LEAK), "secret value leaked into the file");
    assert!(text.contains("$secret"), "{text}");
    assert!(text.contains(NAME), "{text}");

    let imported = boot
        .ui
        .request(
            6,
            Command::ImportTemplate {
                source: TemplateSourceDto::File { path },
            },
        )
        .await;
    let CommandOutput::TemplateImported { template } = imported else {
        panic!("expected TemplateImported, got {imported:?}");
    };
    assert_eq!(template.counts.mcp_servers, 1);

    let second_git = crate::common::make_git_dir();
    let second = boot
        .ui
        .create_project(7, "second", &second_git.path().to_string_lossy())
        .await;
    let before = preview(&mut boot.ui, 8, &template.id, &second).await;
    assert_eq!(before.missing_secrets, vec![NAME.to_owned()], "{before:?}");

    create_secret(&mut boot.ui, 9, &second, OTHER).await;
    let after = preview(&mut boot.ui, 10, &template.id, &second).await;
    assert!(after.missing_secrets.is_empty(), "{after:?}");

    let applied = boot
        .ui
        .request(
            11,
            Command::ApplyTemplate {
                template: template.id,
                project: second.clone(),
            },
        )
        .await;
    let CommandOutput::TemplateApplied { report } = applied else {
        panic!("expected TemplateApplied, got {applied:?}");
    };
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert!(
        report.missing_secrets.is_empty(),
        "{:?}",
        report.missing_secrets
    );

    let listed = boot
        .ui
        .request(12, Command::ListMcpServers { project: second })
        .await;
    let CommandOutput::McpServers { servers } = listed else {
        panic!("expected McpServers");
    };
    let github = servers
        .iter()
        .find(|row| row.name == "github")
        .expect("server applied");
    assert!(
        !github.missing_secret,
        "binding must resolve to the target secret"
    );

    for frame in &boot.ui.seen {
        assert!(crate::common::text_omits(frame, &[LEAK, OTHER]), "{frame}");
    }
    crate::common::sqlite_omits(boot.data.path(), &[LEAK, OTHER]);
}
