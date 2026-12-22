//! `/ui` project archive: export with progress and cancel, inspect, import, path checks.

use super::*;
use kas_protocol::{
    ArchiveOptions, ImportChoice, ImportMode, Outcome as Wire, ProjectId, ProjectOutcome,
};
use kas_server::testing::WsStream;
use std::path::Path;
use std::time::Duration;

fn options() -> ArchiveOptions {
    ArchiveOptions {
        include_history: false,
        include_index: false,
        include_attachments: false,
    }
}

/// Reads frames until the response to `id`, then the events that still follow it. Events and
/// responses leave the socket through different queues, so their order is not fixed.
async fn response_and_events(ws: &mut WsStream, id: RequestId) -> (Wire, Vec<Event>) {
    let mut events = Vec::new();
    let outcome = loop {
        match recv_server(ws).await {
            ServerMessage::Response { id: got, outcome } if got == id => break outcome,
            ServerMessage::Event { event } => events.push(event),
            other => panic!("unexpected frame: {other:?}"),
        }
    };
    while let Some(message) = recv_server_timeout(ws, Duration::from_millis(150)).await {
        if let ServerMessage::Event { event } = message {
            events.push(event);
        }
    }
    (outcome, events)
}

async fn inspect(ws: &mut WsStream, id: u32, path: &Path) -> Wire {
    let id = RequestId(id);
    send_request(
        ws,
        id,
        Command::InspectArchive {
            path: path.to_string_lossy().into_owned(),
        },
    )
    .await;
    response_and_events(ws, id).await.0
}

async fn two_projects(ws: &mut WsStream) -> (ProjectId, ProjectId, Vec<tempfile::TempDir>) {
    let (a, b) = (make_git_dir(), make_git_dir());
    let first = create_project(ws, "Alpha", a.path().to_string_lossy().into_owned()).await;
    let second = create_project(ws, "Beta", b.path().to_string_lossy().into_owned()).await;
    (first, second, vec![a, b])
}

fn export_command(projects: Vec<ProjectId>, path: &Path) -> Command {
    Command::ExportProjects {
        projects,
        options: options(),
        path: path.to_string_lossy().into_owned(),
    }
}

fn failure(outcome: Wire) -> kas_protocol::ApiError {
    match outcome {
        Wire::Failure { error } => error,
        Wire::Success { output } => panic!("expected a failure, got {output:?}"),
    }
}

#[tokio::test]
async fn export_reports_progress_and_writes_the_file() {
    let (mut ws, _harness) = connect_welcomed("secret").await;
    let (first, second, _dirs) = two_projects(&mut ws).await;
    let out = tempfile::tempdir().expect("out dir");
    let target = out.path().join("all.agentspace");

    send_request(
        &mut ws,
        RequestId(10),
        export_command(vec![first.clone(), second.clone()], &target),
    )
    .await;
    let (outcome, events) = response_and_events(&mut ws, RequestId(10)).await;
    let Wire::Success {
        output: CommandOutput::ExportReport { report },
    } = outcome
    else {
        panic!("expected an export report");
    };
    assert_eq!(report.path, target.to_string_lossy());
    assert_eq!(report.projects.len(), 2);
    assert!(target.is_file());
    assert!(!out.path().join("all.agentspace.part").exists());

    let progress: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Event::ExportProgress {
                project,
                name,
                index,
                total,
                entity,
                ..
            } => Some((
                project.clone(),
                name.clone(),
                *index,
                *total,
                entity.clone(),
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        progress,
        vec![
            (first, "Alpha".into(), 1, 2, "tasks.jsonl".into()),
            (second, "Beta".into(), 2, 2, "tasks.jsonl".into()),
        ]
    );
}

#[tokio::test]
async fn cancel_export_stops_it_and_leaves_no_file() {
    let (mut ws, harness) = connect_welcomed("secret").await;
    let (first, _second, _dirs) = two_projects(&mut ws).await;
    let out = tempfile::tempdir().expect("out dir");
    let target = out.path().join("gone.agentspace");
    harness.archive.hold_writes();

    send_request(&mut ws, RequestId(11), export_command(vec![first], &target)).await;
    loop {
        if let ServerMessage::Event {
            event: Event::ExportProgress { .. },
        } = recv_server(&mut ws).await
        {
            break;
        }
    }
    assert!(out.path().join("gone.agentspace.part").exists());

    send_request(&mut ws, RequestId(12), Command::CancelExport).await;
    let mut replies = std::collections::HashMap::new();
    while replies.len() < 2 {
        if let ServerMessage::Response { id, outcome } = recv_server(&mut ws).await {
            replies.insert(id.0, outcome);
        }
    }
    assert!(matches!(
        replies.remove(&12),
        Some(Wire::Success {
            output: CommandOutput::Done
        })
    ));
    let cancelled = replies.remove(&11).expect("export response");
    assert!(failure(cancelled).message.contains("cancelled"));
    assert!(!target.exists());
    assert!(!out.path().join("gone.agentspace.part").exists());
    harness.archive.release();
}

#[tokio::test]
async fn a_second_export_is_refused_while_one_runs() {
    let (mut ws, harness) = connect_welcomed("secret").await;
    let (first, second, _dirs) = two_projects(&mut ws).await;
    let out = tempfile::tempdir().expect("out dir");
    harness.archive.hold_writes();

    send_request(
        &mut ws,
        RequestId(13),
        export_command(vec![first], &out.path().join("one.agentspace")),
    )
    .await;
    loop {
        if let ServerMessage::Event {
            event: Event::ExportProgress { .. },
        } = recv_server(&mut ws).await
        {
            break;
        }
    }
    send_request(
        &mut ws,
        RequestId(14),
        export_command(vec![second], &out.path().join("two.agentspace")),
    )
    .await;
    let (outcome, _) = response_and_events(&mut ws, RequestId(14)).await;
    let error = failure(outcome);
    assert_eq!(error.code, ErrorCode::Busy);
    assert!(error.message.contains("already running"));

    harness.archive.release();
    let (done, _) = response_and_events(&mut ws, RequestId(13)).await;
    assert!(matches!(done, Wire::Success { .. }));
    assert!(!out.path().join("two.agentspace").exists());
}

#[tokio::test]
async fn relative_paths_and_empty_selections_are_refused() {
    let (mut ws, _harness) = connect_welcomed("secret").await;
    let (first, _second, _dirs) = two_projects(&mut ws).await;
    let commands = [
        export_command(vec![first], Path::new("relative.agentspace")),
        export_command(Vec::new(), &std::env::temp_dir().join("none.agentspace")),
        Command::InspectArchive {
            path: "relative.agentspace".into(),
        },
        Command::ImportArchive {
            path: "relative.agentspace".into(),
            choices: Vec::new(),
        },
    ];
    for (index, command) in commands.into_iter().enumerate() {
        let id = RequestId(20 + u32::try_from(index).expect("small"));
        send_request(&mut ws, id, command).await;
        let (outcome, _) = response_and_events(&mut ws, id).await;
        assert_eq!(failure(outcome).code, ErrorCode::BadRequest, "{index}");
    }
    assert!(!Path::new("relative.agentspace").exists());
}

#[tokio::test]
async fn inspect_returns_the_preview_and_missing_files_fail() {
    let (mut ws, harness) = connect_welcomed("secret").await;
    let id = "6f1c1a0e-0000-4000-8000-000000000001";
    harness.archive.set_contents(&[(id, "Gamma")]);
    let dir = tempfile::tempdir().expect("dir");
    let file = dir.path().join("in.agentspace");
    std::fs::write(&file, b"stub").expect("write");

    let outcome = inspect(&mut ws, 30, &file).await;
    let Wire::Success {
        output: CommandOutput::ArchivePreview { preview },
    } = outcome
    else {
        panic!("expected a preview");
    };
    assert_eq!(preview.size_bytes, 4);
    assert_eq!(preview.projects.len(), 1);
    assert_eq!(preview.projects[0].name, "Gamma");
    assert!(preview.projects[0].repos[0].missing);

    let outcome = inspect(&mut ws, 31, &dir.path().join("nope.agentspace")).await;
    assert!(failure(outcome).message.contains("Not an archive"));
}

#[tokio::test]
async fn import_applies_the_choices_and_reports_progress() {
    let (mut ws, harness) = connect_welcomed("secret").await;
    let (keep, skip) = (
        "6f1c1a0e-0000-4000-8000-000000000002",
        "6f1c1a0e-0000-4000-8000-000000000003",
    );
    harness
        .archive
        .set_contents(&[(keep, "Delta"), (skip, "Echo")]);
    let dir = tempfile::tempdir().expect("dir");
    let file = dir.path().join("in.agentspace");
    std::fs::write(&file, b"stub").expect("write");

    send_request(
        &mut ws,
        RequestId(40),
        Command::ImportArchive {
            path: file.to_string_lossy().into_owned(),
            choices: vec![
                ImportChoice {
                    project: ProjectId::new(keep),
                    mode: ImportMode::Copy,
                    repos: Vec::new(),
                },
                ImportChoice {
                    project: ProjectId::new(skip),
                    mode: ImportMode::Skip,
                    repos: Vec::new(),
                },
            ],
        },
    )
    .await;
    let (outcome, events) = response_and_events(&mut ws, RequestId(40)).await;
    let Wire::Success {
        output: CommandOutput::ImportReport { report },
    } = outcome
    else {
        panic!("expected an import report");
    };
    assert_eq!(report.projects.len(), 2);
    assert!(matches!(
        report.projects[0].outcome,
        ProjectOutcome::Imported { .. }
    ));
    assert!(matches!(
        report.projects[1].outcome,
        ProjectOutcome::Skipped
    ));
    let imported = harness.archive.imported.lock().expect("lock").clone();
    assert_eq!(imported.len(), 1);
    assert_eq!(imported[0].0, keep);

    let steps: Vec<(u32, u32)> = events
        .iter()
        .filter_map(|event| match event {
            Event::ImportProgress { done, total } => Some((*done, *total)),
            _ => None,
        })
        .collect();
    assert_eq!(steps, vec![(0, 1), (1, 1)]);
}

#[tokio::test]
async fn import_with_a_choice_for_an_unknown_project_fails() {
    let (mut ws, harness) = connect_welcomed("secret").await;
    harness
        .archive
        .set_contents(&[("6f1c1a0e-0000-4000-8000-000000000004", "Zeta")]);
    let dir = tempfile::tempdir().expect("dir");
    let file = dir.path().join("in.agentspace");
    std::fs::write(&file, b"stub").expect("write");
    send_request(
        &mut ws,
        RequestId(41),
        Command::ImportArchive {
            path: file.to_string_lossy().into_owned(),
            choices: vec![ImportChoice {
                project: ProjectId::new("not-a-uuid"),
                mode: ImportMode::Copy,
                repos: Vec::new(),
            }],
        },
    )
    .await;
    let (outcome, _) = response_and_events(&mut ws, RequestId(41)).await;
    assert_eq!(failure(outcome).code, ErrorCode::BadRequest);
    tokio::time::sleep(Duration::from_millis(10)).await;
}
