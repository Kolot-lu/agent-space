//! `/ui` project templates: gallery, import, preview, apply and error shapes.

use super::*;
use kas_protocol::{
    ProjectId, TemplateApplyReportDto, TemplateChangeOpDto, TemplatePreviewDto, TemplateSourceDto,
    TemplateSummaryDto,
};
use kas_server::testing::WsStream;

const DOC: &str = r#"{
  "format": 1,
  "name": "Team defaults",
  "description": "Shared team rules",
  "rules": [{"title": "Run the tests before review", "scope": "project"}],
  "autonomy": {"mode": "semi", "max_consecutive_failures": 4,
               "budget": {}, "reviewer": {"enabled": false, "choice": null}}
}"#;

async fn call(ws: &mut WsStream, id: u32, command: Command) -> Outcome {
    send_request(ws, RequestId(id), command).await;
    expect_success(ws, RequestId(id)).await
}

async fn list(ws: &mut WsStream, id: u32) -> Vec<TemplateSummaryDto> {
    let Outcome::Success {
        output: CommandOutput::Templates { templates },
    } = call(ws, id, Command::ListTemplates).await
    else {
        panic!("expected Templates");
    };
    templates
}

fn write_doc(dir: &std::path::Path, name: &str, text: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, text).expect("write template");
    path.display().to_string()
}

async fn preview(
    ws: &mut WsStream,
    id: u32,
    template: &str,
    project: &ProjectId,
) -> TemplatePreviewDto {
    let outcome = call(
        ws,
        id,
        Command::PreviewTemplate {
            template: template.to_owned(),
            project: project.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::TemplatePreview { preview },
    } = outcome
    else {
        panic!("expected TemplatePreview, got {outcome:?}");
    };
    preview
}

#[tokio::test]
async fn gallery_import_preview_apply_and_remove_round_trip() {
    let (mut ws, _harness) = connect_welcomed("tok").await;
    let starters = list(&mut ws, 1).await;
    assert_eq!(starters.len(), 2, "{starters:?}");

    let dir = tempfile::tempdir().expect("dir");
    let file = write_doc(dir.path(), "team.kastemplate", DOC);
    let Outcome::Success {
        output: CommandOutput::TemplateImported { template },
    } = call(
        &mut ws,
        2,
        Command::ImportTemplate {
            source: TemplateSourceDto::File { path: file },
        },
    )
    .await
    else {
        panic!("expected TemplateImported");
    };
    assert_eq!(template.name, "Team defaults");
    assert_eq!(template.counts.rules, 1);
    assert_eq!(list(&mut ws, 3).await.len(), 3);

    let Outcome::Success {
        output: CommandOutput::Template { template: detail },
    } = call(
        &mut ws,
        4,
        Command::GetTemplate {
            template: template.id.clone(),
        },
    )
    .await
    else {
        panic!("expected Template");
    };
    assert_eq!(detail.rules[0].title, "Run the tests before review");
    assert_eq!(detail.autonomy.expect("autonomy").mode, "semi");

    let git = make_git_dir();
    let project = create_project(&mut ws, "Alpha", git.path().display().to_string()).await;
    let shown = preview(&mut ws, 5, &template.id, &project).await;
    assert_eq!(shown.added, 2, "{shown:?}");
    assert!(
        shown
            .changes
            .iter()
            .all(|line| line.op == TemplateChangeOpDto::Add)
    );

    let Outcome::Success {
        output: CommandOutput::TemplateApplied { report },
    } = call(
        &mut ws,
        6,
        Command::ApplyTemplate {
            template: template.id.clone(),
            project: project.clone(),
        },
    )
    .await
    else {
        panic!("expected TemplateApplied");
    };
    let TemplateApplyReportDto {
        changeset,
        applied,
        failed,
        ..
    } = report;
    assert!(changeset.is_some());
    assert_eq!(applied, 2);
    assert!(failed.is_empty(), "{failed:?}");

    let again = preview(&mut ws, 7, &template.id, &project).await;
    assert_eq!(again.added, 0, "{again:?}");

    let removed = call(
        &mut ws,
        8,
        Command::RemoveTemplate {
            template: template.id,
        },
    )
    .await;
    assert!(matches!(removed, Outcome::Success { .. }));
    assert_eq!(list(&mut ws, 9).await.len(), 2);
}

#[tokio::test]
async fn export_writes_the_file_and_refuses_to_overwrite() {
    let (mut ws, _harness) = connect_welcomed("tok").await;
    let git = make_git_dir();
    let project = create_project(&mut ws, "Alpha", git.path().display().to_string()).await;
    let dir = tempfile::tempdir().expect("dir");
    let target = dir.path().join("out").display().to_string();
    let export = |path: String, project: ProjectId| Command::ExportProjectTemplate {
        project,
        name: "Alpha setup".into(),
        description: "d".into(),
        path,
    };
    let Outcome::Success {
        output: CommandOutput::TemplateExported { path },
    } = call(&mut ws, 1, export(target.clone(), project.clone())).await
    else {
        panic!("expected TemplateExported");
    };
    assert!(path.ends_with("out.kastemplate"), "{path}");
    assert!(std::path::Path::new(&path).is_file());
    let Outcome::Failure { error } = call(&mut ws, 2, export(target, project)).await else {
        panic!("second export must fail");
    };
    assert_eq!(error.code, ErrorCode::BadRequest);
}

#[tokio::test]
async fn a_file_in_the_wrong_format_is_a_bad_request() {
    let (mut ws, _harness) = connect_welcomed("tok").await;
    let dir = tempfile::tempdir().expect("dir");
    let file = write_doc(
        dir.path(),
        "old.kastemplate",
        r#"{"format": 2, "name": "x"}"#,
    );
    let Outcome::Failure { error } = call(
        &mut ws,
        1,
        Command::ImportTemplate {
            source: TemplateSourceDto::File { path: file },
        },
    )
    .await
    else {
        panic!("expected failure");
    };
    assert_eq!(error.code, ErrorCode::BadRequest);
    assert!(error.message.contains("format"), "{}", error.message);
    assert_eq!(list(&mut ws, 2).await.len(), 2);
}
