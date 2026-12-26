//! Applying a template through the changeset service.

use super::support::{fixture, role, semi_policy};
use kas_app::ports::ToolingRepo;
use kas_app::{ChangeOp, ProjectScope};
use kas_domain::{ChangeAuthor, EnvValue, ItemStatus, McpTransport, RecordStatus};

#[tokio::test]
async fn apply_adds_every_part_as_one_changeset_and_undo_reverses_it() {
    let fx = fixture().await;
    let id = fx.import_file(&fx.export_seeded().await).await;
    let report = fx
        .templates
        .apply(&id, fx.other, ChangeAuthor::User)
        .await
        .expect("apply");
    assert_eq!(report.applied, 6, "role, 2 rules, server, skill, autonomy");
    assert_eq!((report.pending, report.skipped), (0, 0));
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert_eq!(report.missing_secrets, ["GITHUB_TOKEN"]);
    let sheet = fx
        .changesets
        .get(fx.other, report.changeset.expect("changeset"))
        .await
        .expect("sheet");
    assert_eq!(sheet.items().len(), 6);
    assert!(
        sheet
            .items()
            .iter()
            .all(|item| *item.status() == ItemStatus::Applied)
    );

    assert!(
        fx.settings
            .role_override(fx.other, &role("backend"))
            .is_some()
    );
    let rules = fx
        .rules
        .list(
            fx.other,
            kas_app::RuleFilter {
                statuses: vec![RecordStatus::Proposed],
                tag: None,
                scope: None,
            },
        )
        .await
        .expect("rules");
    assert_eq!(rules.len(), 2, "rules arrive as proposals");
    let servers = fx
        .tooling_repo
        .list_servers(fx.other)
        .await
        .expect("servers");
    assert_eq!(servers.len(), 1);
    let McpTransport::Stdio { env, .. } = servers[0].transport() else {
        panic!("stdio");
    };
    assert!(
        env.iter().all(|binding| binding.name() != "TOKEN"),
        "an unresolved secret is dropped, never invented"
    );
    assert!(
        env.iter()
            .any(|binding| matches!(binding.value(), EnvValue::Plain { value } if value == "1"))
    );
    let skills = fx
        .tooling_repo
        .list_skills(Some(fx.other))
        .await
        .expect("skills");
    assert_eq!(skills.len(), 1);
    assert_eq!(
        fx.autonomy.get(fx.other).await.expect("autonomy").policy,
        semi_policy()
    );
    // The fixture serializes the tests of this file, so no other test has a staging folder open.
    let mine = format!("kas-template-{}-", std::process::id());
    assert!(
        std::fs::read_dir(std::env::temp_dir())
            .expect("tmp")
            .flatten()
            .all(|entry| !entry.file_name().to_string_lossy().starts_with(&mine)),
        "staging folder removed"
    );

    fx.changesets
        .undo(fx.other, sheet.id(), None)
        .await
        .expect("undo");
    assert!(
        fx.settings
            .role_override(fx.other, &role("backend"))
            .is_none()
    );
    assert!(
        fx.tooling_repo
            .list_servers(fx.other)
            .await
            .expect("servers")
            .is_empty()
    );
    assert!(
        fx.tooling_repo
            .list_skills(Some(fx.other))
            .await
            .expect("skills")
            .is_empty()
    );
}

#[tokio::test]
async fn applying_twice_changes_nothing_the_second_time() {
    let fx = fixture().await;
    let id = fx.import_file(&fx.export_seeded().await).await;
    fx.templates
        .apply(&id, fx.other, ChangeAuthor::User)
        .await
        .expect("first");
    let preview = fx.templates.preview(&id, fx.other).await.expect("preview");
    assert!(
        preview.changes.iter().all(|line| line.op != ChangeOp::Add),
        "{preview:?}"
    );
    let second = fx
        .templates
        .apply(&id, fx.other, ChangeAuthor::User)
        .await
        .expect("second");
    assert_eq!(second.changeset, None);
    assert_eq!((second.applied, second.pending), (0, 0));
    assert_eq!(second.skipped, 5);
    assert_eq!(
        fx.changesets
            .list(fx.other, false, 10)
            .await
            .expect("list")
            .len(),
        1
    );
}

#[tokio::test]
async fn apply_uses_the_secret_of_that_name_when_the_project_has_it() {
    let fx = fixture().await;
    let id = fx.import_file(&fx.export_seeded().await).await;
    // The same name in the target project, from pasted JSON.
    fx.tooling
        .add_from_json(
            ProjectScope::Owner,
            fx.other,
            r#"{"mcpServers":{"seed":{"command":"x","env":{"TOKEN":"another-secret-value-123"}}}}"#,
        )
        .await
        .expect("seed");
    assert!(
        fx.secrets
            .list(fx.other, None, None)
            .await
            .expect("list")
            .iter()
            .any(|s| s.name().as_str() == "SEED_TOKEN")
    );
    let preview = fx.templates.preview(&id, fx.other).await.expect("preview");
    assert_eq!(
        preview.missing_secrets,
        ["GITHUB_TOKEN"],
        "other names do not count"
    );
}

#[tokio::test]
async fn an_agent_leaves_sensitive_items_pending() {
    let fx = fixture().await;
    let id = fx.import_file(&fx.export_seeded().await).await;
    let report = fx
        .templates
        .apply(&id, fx.other, ChangeAuthor::Agent { agent: fx.agent })
        .await
        .expect("apply");
    assert!(
        report.pending >= 3,
        "server, skill and autonomy wait: {report:?}"
    );
    assert!(report.applied >= 3, "role and rules are safe: {report:?}");
    assert!(
        fx.tooling_repo
            .list_servers(fx.other)
            .await
            .expect("servers")
            .is_empty()
    );
}

#[tokio::test]
async fn items_that_cannot_apply_are_reported_not_fatal() {
    let fx = fixture().await;
    let path = fx.write(
        "mixed.kastemplate",
        r#"{"format":1,"name":"Mixed",
            "roles":[{"name":"ghost","provider":"claude","model":"no-such-model"},
                     {"name":"backend","provider":"claude","model":"opus"}],
            "rules":[{"title":"One rule"}]}"#,
    );
    let id = fx.import_file(&path).await;
    let report = fx
        .templates
        .apply(&id, fx.other, ChangeAuthor::User)
        .await
        .expect("apply");
    assert_eq!(report.applied, 2, "{report:?}");
    assert_eq!(report.failed.len(), 1);
    assert!(
        report.failed[0].starts_with("Role ghost"),
        "{:?}",
        report.failed
    );
    assert!(
        fx.settings
            .role_override(fx.other, &role("backend"))
            .is_some()
    );
}
