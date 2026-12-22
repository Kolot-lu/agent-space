//! Exporting a project and importing the file back.

use super::support::{LEAK, doc_of, fixture, role, semi_policy};
use kas_app::ports::ToolingRepo;
use kas_app::{AppError, TemplateSource};

#[tokio::test]
async fn export_then_import_round_trips_every_part() {
    let fx = fixture().await;
    let path = fx.export_seeded().await;
    assert_eq!(
        path.extension().and_then(|e| e.to_str()),
        Some("kastemplate")
    );
    let bytes = std::fs::read(&path).expect("file");
    let exported = doc_of(&bytes);
    assert_eq!(exported.name, "Seeded");
    assert_eq!(exported.description, "From the first project");
    assert_eq!(exported.roles.len(), 1);
    assert_eq!(exported.roles[0].name, role("backend"));
    assert_eq!(exported.rules.len(), 2);
    assert_eq!(exported.mcp_servers.len(), 1);
    assert_eq!(exported.skills.len(), 1);
    assert!(
        exported.skills[0]
            .files
            .iter()
            .any(|file| file.path == "SKILL.md")
    );
    assert_eq!(exported.autonomy, Some(semi_policy()));

    let summary = fx
        .templates
        .import(TemplateSource::File { path: path.clone() })
        .await
        .expect("import");
    assert_eq!(summary.counts.roles, 1);
    assert_eq!(summary.counts.rules, 2);
    assert_eq!(summary.counts.mcp_servers, 1);
    assert_eq!(summary.counts.skills, 1);
    assert!(summary.counts.autonomy);
    let imported = fx.templates.get(&summary.id).await.expect("get");
    assert_eq!(imported.doc, exported);
    assert_eq!(imported.doc.to_bytes().expect("bytes"), bytes);
}

#[tokio::test]
async fn a_secret_value_never_reaches_the_exported_bytes() {
    let fx = fixture().await;
    let path = fx.export_seeded().await;
    let text = std::fs::read_to_string(&path).expect("file");
    assert!(!text.contains(LEAK), "{text}");
    assert!(text.contains(r#""$secret": "GITHUB_TOKEN""#), "{text}");
    assert!(text.contains("DEBUG"), "plain flags stay");
    let stored = fx
        .tooling_repo
        .list_servers(fx.project)
        .await
        .expect("stored");
    assert_eq!(stored.len(), 1);
}

#[tokio::test]
async fn export_refuses_an_existing_file_and_an_unknown_project() {
    let fx = fixture().await;
    let path = fx.write("taken.kastemplate", "x");
    let exists = fx
        .templates
        .export(fx.project, "Name", "", &path)
        .await
        .expect_err("exists");
    assert!(matches!(exists, AppError::Validation(text) if text.contains("already exists")));
    let unknown = kas_domain::ProjectId::from_uuid(uuid::Uuid::from_u128(7));
    let missing = fx
        .templates
        .export(unknown, "Name", "", &fx.dir.path().join("none"))
        .await
        .expect_err("missing");
    assert!(matches!(missing, AppError::NotFound { .. }));
    let nameless = fx
        .templates
        .export(fx.project, "  ", "", &fx.dir.path().join("blank"))
        .await
        .expect_err("name");
    assert!(matches!(nameless, AppError::Validation(_)));
    assert!(!fx.dir.path().join("blank.kastemplate").exists());
}

#[tokio::test]
async fn an_empty_project_exports_an_empty_template_without_autonomy() {
    let fx = fixture().await;
    let doc = fx
        .templates
        .export_doc(fx.other, "Bare", "")
        .await
        .expect("doc");
    assert!(doc.roles.is_empty() && doc.rules.is_empty() && doc.skills.is_empty());
    assert!(doc.mcp_servers.is_empty());
    assert_eq!(doc.autonomy, None);
}
