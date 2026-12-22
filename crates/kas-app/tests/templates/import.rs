//! Importing from a file or a git repository, and refusing bad files.

use super::support::fixture;
use kas_app::{AppError, StoredSource, TemplateOrigin, TemplateSource};
use std::path::PathBuf;

const MINIMAL: &str = r#"{"format":1,"name":"Team rules","description":"Shared","rules":[{"title":"Cite file:line"}]}"#;

fn validation(err: AppError) -> String {
    match err {
        AppError::Validation(text) => text,
        other => panic!("expected validation, got {other:?}"),
    }
}

#[tokio::test]
async fn file_import_is_listed_after_the_starters_and_reimport_replaces() {
    let fx = fixture().await;
    let path = fx.write("team.kastemplate", MINIMAL);
    let first = fx
        .templates
        .import(TemplateSource::File { path: path.clone() })
        .await
        .expect("import");
    assert_eq!(first.name, "Team rules");
    assert_eq!(first.counts.rules, 1);
    assert!(matches!(
        first.origin,
        TemplateOrigin::Imported(StoredSource::File { .. })
    ));
    let again = fx
        .templates
        .import(TemplateSource::File { path })
        .await
        .expect("again");
    assert_eq!(again.id, first.id);
    let listed = fx.templates.list().await.expect("list");
    assert_eq!(listed.len(), 3);
    assert_eq!(listed[2].id, first.id);
}

#[tokio::test]
async fn malformed_and_unsupported_files_get_clear_errors() {
    let fx = fixture().await;
    let import = |name: &str, text: &str| {
        let path = fx.write(name, text);
        let templates = std::sync::Arc::clone(&fx.templates);
        async move {
            templates
                .import(TemplateSource::File { path })
                .await
                .expect_err("bad")
        }
    };
    assert!(
        validation(import("a.kastemplate", "not json").await).starts_with("Not a template file")
    );
    assert!(
        validation(import("b.kastemplate", r#"{"name":"x"}"#).await)
            .contains("`format` is missing")
    );
    let wrong = validation(import("c.kastemplate", r#"{"format":2,"name":"x"}"#).await);
    assert!(wrong.contains("Unsupported template format 2"), "{wrong}");
    let nameless = validation(import("d.kastemplate", r#"{"format":1,"name":" "}"#).await);
    assert!(nameless.contains("name"), "{nameless}");
    let dup = validation(
        import(
            "e.kastemplate",
            r#"{"format":1,"name":"x","roles":[
              {"name":"a","provider":"claude","model":"opus"},
              {"name":"a","provider":"claude","model":"opus"}]}"#,
        )
        .await,
    );
    assert!(dup.contains("Duplicate role `a`"), "{dup}");
    let skill = validation(
        import(
            "f.kastemplate",
            r#"{"format":1,"name":"x","skills":[{"name":"s","files":[{"path":"../x","content":""}]}]}"#,
        )
        .await,
    );
    assert!(skill.contains("no SKILL.md"), "{skill}");
    let missing = fx
        .templates
        .import(TemplateSource::File {
            path: PathBuf::from("/nonexistent/none.kastemplate"),
        })
        .await
        .expect_err("missing");
    assert!(validation(missing).starts_with("Cannot read"));
    assert_eq!(fx.templates.list().await.expect("list").len(), 2);
}

#[tokio::test]
async fn oversized_skill_files_are_refused() {
    let fx = fixture().await;
    let big = "x".repeat(256 * 1024 + 1);
    let text = format!(
        r#"{{"format":1,"name":"x","skills":[{{"name":"s","files":[{{"path":"SKILL.md","content":"{big}"}}]}}]}}"#
    );
    let path = fx.write("big.kastemplate", &text);
    let err = fx
        .templates
        .import(TemplateSource::File { path })
        .await
        .expect_err("big");
    assert!(validation(err).contains("larger than 256 KB"));
}

#[tokio::test]
async fn git_import_reads_the_file_at_the_root_or_in_a_sub_path() {
    let fx = fixture().await;
    fx.cloner.with_file("template.kastemplate", MINIMAL);
    fx.cloner.with_file(
        "backend/template.kastemplate",
        r#"{"format":1,"name":"Backend only"}"#,
    );
    let root = fx
        .templates
        .import(TemplateSource::Git {
            url: "file:///srv/example.invalid/templates.git".to_owned(),
            path: None,
        })
        .await
        .expect("root");
    assert_eq!(root.name, "Team rules");
    let nested = fx
        .templates
        .import(TemplateSource::Git {
            url: "file:///srv/example.invalid/templates.git".to_owned(),
            path: Some("backend".to_owned()),
        })
        .await
        .expect("nested");
    assert_eq!(nested.name, "Backend only");
    let calls = fx.cloner.calls();
    assert_eq!(calls.len(), 2);
    assert!(
        calls.iter().all(|(_, into)| !into.exists()),
        "temp clone removed"
    );
    assert_eq!(fx.templates.list().await.expect("list").len(), 4);
}

#[tokio::test]
async fn git_import_reports_a_missing_file_a_bad_sub_path_and_clone_failures() {
    let fx = fixture().await;
    let url = "file:///srv/example.invalid/empty.git".to_owned();
    let missing = fx
        .templates
        .import(TemplateSource::Git {
            url: url.clone(),
            path: None,
        })
        .await
        .expect_err("no file");
    assert!(validation(missing).contains("no template.kastemplate"));
    let escape = fx
        .templates
        .import(TemplateSource::Git {
            url: url.clone(),
            path: Some("../up".to_owned()),
        })
        .await
        .expect_err("escape");
    assert!(validation(escape).contains("not a folder inside the repository"));
    fx.cloner.fail_with("repository not found");
    let failed = fx
        .templates
        .import(TemplateSource::Git { url, path: None })
        .await
        .expect_err("clone");
    assert!(validation(failed).contains("repository not found"));
}
