//! Import sources, preview, import writes and export rendering.

use super::support::{activate, fx, input, rules_changed, titles, tracked_file};
use kas_app::{AppError, RuleInput};
use kas_domain::{
    PlanNodeKind, RecordStatus, RuleFileFormat, RuleIssueKind, RuleScope, RuleSource, Sender,
};

const AGENTS: &str = "\
# Rules

- Always run clippy before opening a review.
- Keep generated files out of the crate sources.
";

#[tokio::test]
async fn sources_list_only_detected_tracked_files() {
    let fx = fx().await;
    fx.files.set_tracked(vec![
        tracked_file("README.md"),
        tracked_file("docs/AGENTS.md"),
        tracked_file("CLAUDE.md"),
        tracked_file(".cursor/rules/core.mdc"),
        tracked_file("agents.md"),
    ]);
    fx.files.set_content("docs/AGENTS.md", AGENTS);
    fx.files.set_content("CLAUDE.md", AGENTS);
    fx.files.set_content(
        ".cursor/rules/core.mdc",
        "- Keep generated files out of sources.\n",
    );
    let sources = fx.rules.import_sources(fx.project).await.expect("sources");
    let paths: Vec<&str> = sources.iter().map(|row| row.path.as_str()).collect();
    assert_eq!(
        paths,
        vec![".cursor/rules/core.mdc", "CLAUDE.md", "docs/AGENTS.md"]
    );
    assert_eq!(sources[2].format, RuleFileFormat::AgentsMd);
    assert!(sources[2].lines >= 3, "{:?}", sources[2]);
}

#[tokio::test]
async fn preview_rejects_unknown_missing_and_too_large_files() {
    let fx = fx().await;
    fx.files
        .set_tracked(vec![tracked_file("AGENTS.md"), tracked_file("CLAUDE.md")]);
    fx.files.set_content("AGENTS.md", AGENTS);
    let unknown = fx
        .rules
        .preview_import(fx.project, "README.md")
        .await
        .expect_err("unknown");
    assert!(matches!(unknown, AppError::Validation(_)), "{unknown:?}");

    let missing = fx
        .rules
        .preview_import(fx.project, "CLAUDE.md")
        .await
        .expect_err("missing");
    match missing {
        AppError::Validation(message) => {
            assert_eq!(message, "file is binary, missing or too large");
        }
        other => panic!("{other:?}"),
    }

    fx.files
        .set_content("CLAUDE.md", "x".repeat(256 * 1024 + 1));
    let large = fx
        .rules
        .preview_import(fx.project, "CLAUDE.md")
        .await
        .expect_err("large");
    match large {
        AppError::Validation(message) => {
            assert_eq!(message, "file is binary, missing or too large");
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn preview_attaches_a_duplicate_issue() {
    let fx = fx().await;
    activate(
        &fx,
        "Always run clippy before opening a review",
        RuleScope::Project,
    )
    .await;
    fx.files.set_tracked(vec![tracked_file("AGENTS.md")]);
    fx.files.set_content("AGENTS.md", AGENTS);
    let preview = fx
        .rules
        .preview_import(fx.project, "AGENTS.md")
        .await
        .expect("preview");
    assert_eq!(preview.path, "AGENTS.md");
    assert!(!preview.items.is_empty(), "{preview:?}");
    let hit = preview
        .items
        .iter()
        .find(|item| item.candidate.title.starts_with("Always run clippy"))
        .expect("candidate");
    assert!(
        hit.issues
            .iter()
            .any(|issue| issue.kind == RuleIssueKind::Duplicate),
        "{hit:?}"
    );
}

#[tokio::test]
async fn import_writes_active_import_rules_and_one_event() {
    let fx = fx().await;
    let before = rules_changed(&fx);
    let views = fx
        .rules
        .import(
            fx.project,
            vec![
                input(
                    "Always run clippy before opening a review",
                    "Always run clippy before opening a review",
                    RuleScope::Project,
                ),
                input(
                    "Keep generated files out of the crate sources",
                    "Keep generated files out of the crate sources",
                    RuleScope::Project,
                ),
            ],
        )
        .await
        .expect("import");
    assert_eq!(views.len(), 2);
    for view in &views {
        assert_eq!(view.record.status(), RecordStatus::Active);
        assert_eq!(view.meta.source(), RuleSource::Import);
        assert_eq!(view.meta.proposed_by(), &Sender::User);
    }
    assert_eq!(rules_changed(&fx), before + 1);
    let listed = fx
        .rules
        .list(
            fx.project,
            kas_app::RuleFilter {
                statuses: Vec::new(),
                tag: None,
                scope: None,
            },
        )
        .await
        .expect("list");
    assert_eq!(listed.len(), 2);
}

#[tokio::test]
async fn import_validates_every_item_before_writing() {
    let fx = fx().await;
    let err = fx
        .rules
        .import(
            fx.project,
            vec![
                input(
                    "Always run clippy before opening a review",
                    "Always run clippy before opening a review",
                    RuleScope::Project,
                ),
                RuleInput {
                    title: String::new(),
                    body: "body text here for the rule".into(),
                    scope: RuleScope::Project,
                    tags: Vec::new(),
                    reason: None,
                },
            ],
        )
        .await
        .expect_err("invalid");
    assert!(
        matches!(err, AppError::Domain(_) | AppError::Validation(_)),
        "{err:?}"
    );
    let listed = fx
        .rules
        .list(
            fx.project,
            kas_app::RuleFilter {
                statuses: Vec::new(),
                tag: None,
                scope: None,
            },
        )
        .await
        .expect("list");
    assert!(listed.is_empty(), "{listed:?}");
}

#[tokio::test]
async fn export_uses_active_rules_and_plan_module_names() {
    let fx = fx().await;
    let node = super::support::save_node(&fx, None, PlanNodeKind::Product, "Memory store").await;
    fx.rules
        .add_by_user(
            fx.project,
            input(
                "Project rule text here",
                "Project rule text here",
                RuleScope::Project,
            ),
        )
        .await
        .expect("project");
    fx.rules
        .add_by_user(
            fx.project,
            input(
                "Module rule text here now",
                "Module rule text here now",
                RuleScope::Module(node.id()),
            ),
        )
        .await
        .expect("module");
    let proposed =
        super::support::propose(&fx, "Still waiting on this one", RuleScope::Project).await;
    let _ = proposed;
    let files = fx
        .rules
        .export(fx.project, RuleFileFormat::AgentsMd)
        .await
        .expect("export");
    assert_eq!(files.len(), 1);
    let content = &files[0].content;
    assert!(content.contains("## Whole project"), "{content}");
    assert!(content.contains("## Module: Memory store"), "{content}");
    assert!(!content.contains("Still waiting on this one"), "{content}");
    let listed = titles(
        &fx.rules
            .list(
                fx.project,
                kas_app::RuleFilter {
                    statuses: Vec::new(),
                    tag: None,
                    scope: None,
                },
            )
            .await
            .expect("list"),
    );
    assert_eq!(listed.len(), 2);
}
