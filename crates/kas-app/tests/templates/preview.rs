//! The + / ~ / = preview.

use super::support::{claude_opus, fixture, role, rule};
use kas_app::{ChangeOp, ItemKind, TemplatePreview};
use kas_domain::AutonomyMode;

fn lines(preview: &TemplatePreview, kind: ItemKind) -> Vec<(ChangeOp, String, String)> {
    preview
        .changes
        .iter()
        .filter(|line| line.kind == kind)
        .map(|line| (line.op, line.label.clone(), line.note.clone()))
        .collect()
}

#[tokio::test]
async fn an_empty_project_gets_every_part_added() {
    let fx = fixture().await;
    let path = fx.export_seeded().await;
    let id = fx.import_file(&path).await;
    let preview = fx.templates.preview(&id, fx.other).await.expect("preview");
    assert!(preview.changes.iter().all(|line| line.op == ChangeOp::Add));
    assert_eq!(preview.added(), 5);
    assert_eq!(preview.skipped(), 0);
    let roles = lines(&preview, ItemKind::Role);
    assert_eq!(roles[0].1, "Role backend · Claude opus");
    assert_eq!(lines(&preview, ItemKind::Rule)[0].1, "2 rules");
    assert_eq!(
        lines(&preview, ItemKind::McpServer)[0].1,
        "MCP server github"
    );
    assert_eq!(lines(&preview, ItemKind::Skill)[0].1, "Skill rust-style");
    assert_eq!(lines(&preview, ItemKind::Autonomy)[0].1, "Autonomy · semi");
    assert_eq!(preview.missing_secrets, ["GITHUB_TOKEN"]);
    assert!(
        lines(&preview, ItemKind::McpServer)[0]
            .2
            .contains("needs secret GITHUB_TOKEN")
    );
}

#[tokio::test]
async fn previewing_writes_nothing() {
    let fx = fixture().await;
    let id = fx.import_file(&fx.export_seeded().await).await;
    fx.templates.preview(&id, fx.other).await.expect("preview");
    assert!(fx.settings.role_overrides(fx.other).is_empty());
    assert!(
        fx.changesets
            .list(fx.other, false, 10)
            .await
            .expect("list")
            .is_empty()
    );
}

#[tokio::test]
async fn conflicts_are_kept_and_duplicates_are_skipped() {
    let fx = fixture().await;
    // The template asks for another model than the target project uses: conflict.
    let exported = fx.export_seeded().await;
    let text = std::fs::read_to_string(&exported).expect("file");
    let changed = fx.write(
        "sonnet.kastemplate",
        &text.replace("\"opus\"", "\"sonnet\""),
    );
    let id = fx.import_file(&changed).await;
    let other = fx.other;
    fx.settings
        .set_role_override(other, role("backend"), Some(claude_opus()))
        .await
        .expect("role");
    // One of the two rules already exists, spelled differently.
    fx.rules
        .add_by_user(other, rule("  run the CRATE tests   before finishing"))
        .await
        .expect("rule");
    // A server with the same name but another command: conflict. A skill: present.
    fx.tooling
        .add_from_json(
            kas_app::ProjectScope::Owner,
            other,
            r#"{"mcpServers":{"github":{"command":"other","args":[]}}}"#,
        )
        .await
        .expect("server");
    fx.add_skill(other, "rust-style").await;
    // A different autonomy policy: conflict.
    let auto =
        kas_domain::AutonomyPolicy::new(AutonomyMode::Auto, 2, kas_domain::Budget::default())
            .expect("policy");
    fx.autonomy.set_policy(other, auto).await.expect("autonomy");

    let preview = fx.templates.preview(&id, other).await.expect("preview");
    let roles = lines(&preview, ItemKind::Role);
    assert_eq!(roles[0].0, ChangeOp::Keep);
    assert!(roles[0].1.contains("→ keep current"), "{roles:?}");
    let rules = lines(&preview, ItemKind::Rule);
    assert_eq!(
        rules,
        [(
            ChangeOp::Add,
            "1 rule".to_owned(),
            "1 duplicate skipped".to_owned()
        )]
    );
    assert_eq!(lines(&preview, ItemKind::McpServer)[0].0, ChangeOp::Keep);
    assert_eq!(lines(&preview, ItemKind::Skill)[0].0, ChangeOp::Same);
    assert_eq!(lines(&preview, ItemKind::Autonomy)[0].0, ChangeOp::Keep);
    assert_eq!(preview.added(), 1);
    assert_eq!(preview.skipped(), 4);
}

#[tokio::test]
async fn identical_parts_are_the_same() {
    let fx = fixture().await;
    let id = fx.import_file(&fx.export_seeded().await).await;
    // The source project already has all of it.
    let preview = fx
        .templates
        .preview(&id, fx.project)
        .await
        .expect("preview");
    assert!(
        preview.changes.iter().all(|line| line.op == ChangeOp::Same),
        "{preview:?}"
    );
    assert_eq!(preview.added(), 0);
    assert_eq!(lines(&preview, ItemKind::Rule)[0].1, "2 rules");
    assert!(preview.missing_secrets.is_empty());
}

#[tokio::test]
async fn an_unknown_template_or_project_is_not_found() {
    let fx = fixture().await;
    let unknown = kas_domain::ProjectId::from_uuid(uuid::Uuid::from_u128(9));
    assert!(
        fx.templates
            .preview("starter-nextjs-app", unknown)
            .await
            .is_err()
    );
    assert!(fx.templates.preview("missing", fx.project).await.is_err());
}
