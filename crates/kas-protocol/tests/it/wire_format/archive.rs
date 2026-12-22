//! Wire-format tests: project archive commands, outputs and progress events.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

fn options() -> ArchiveOptions {
    ArchiveOptions {
        include_history: true,
        include_index: false,
        include_attachments: false,
    }
}

fn request(id: u32, command: Command) -> ClientMessage {
    ClientMessage::Request {
        id: RequestId(id),
        command,
    }
}

#[test]
fn export_and_cancel_command_shapes() {
    assert_wire(
        &request(
            1,
            Command::ExportProjects {
                projects: vec![ProjectId::new("p1"), ProjectId::new("p2")],
                options: options(),
                path: "/data/out.agentspace".into(),
            },
        ),
        json!({
            "type": "request",
            "id": 1,
            "command": {
                "type": "export_projects",
                "projects": ["p1", "p2"],
                "options": {
                    "include_history": true,
                    "include_index": false,
                    "include_attachments": false
                },
                "path": "/data/out.agentspace"
            }
        }),
    );
    assert_wire(
        &request(2, Command::CancelExport),
        json!({ "type": "request", "id": 2, "command": { "type": "cancel_export" } }),
    );
}

#[test]
fn inspect_and_import_command_shapes() {
    assert_wire(
        &request(
            3,
            Command::InspectArchive {
                path: "/data/in.agentspace".into(),
            },
        ),
        json!({
            "type": "request",
            "id": 3,
            "command": { "type": "inspect_archive", "path": "/data/in.agentspace" }
        }),
    );
    assert_wire(
        &request(
            4,
            Command::ImportArchive {
                path: "/data/in.agentspace".into(),
                choices: vec![ImportChoice {
                    project: ProjectId::new("p1"),
                    mode: ImportMode::Replace,
                    repos: vec![
                        RepoSelection {
                            repo: "api".into(),
                            choice: RepoChoice::UseFolder {
                                path: "/code/api".into(),
                            },
                            confirm_mismatch: true,
                        },
                        RepoSelection {
                            repo: "web".into(),
                            choice: RepoChoice::Clone {
                                url: "git@example.com:o/web.git".into(),
                                into: "/code/web".into(),
                            },
                            confirm_mismatch: false,
                        },
                        RepoSelection {
                            repo: "docs".into(),
                            choice: RepoChoice::Skip,
                            confirm_mismatch: false,
                        },
                    ],
                }],
            },
        ),
        json!({
            "type": "request",
            "id": 4,
            "command": {
                "type": "import_archive",
                "path": "/data/in.agentspace",
                "choices": [{
                    "project": "p1",
                    "mode": "replace",
                    "repos": [
                        {
                            "repo": "api",
                            "choice": { "type": "use_folder", "path": "/code/api" },
                            "confirm_mismatch": true
                        },
                        {
                            "repo": "web",
                            "choice": {
                                "type": "clone",
                                "url": "git@example.com:o/web.git",
                                "into": "/code/web"
                            },
                            "confirm_mismatch": false
                        },
                        {
                            "repo": "docs",
                            "choice": { "type": "skip" },
                            "confirm_mismatch": false
                        }
                    ]
                }]
            }
        }),
    );
}

#[test]
fn archive_commands_are_not_read_only() {
    for command in [
        Command::CancelExport,
        Command::InspectArchive { path: "/a".into() },
        Command::ImportArchive {
            path: "/a".into(),
            choices: Vec::new(),
        },
        Command::ExportProjects {
            projects: Vec::new(),
            options: options(),
            path: "/a".into(),
        },
    ] {
        assert!(!command.is_read_only(), "{}", command.name());
    }
}

fn count(file: &str, rows: u64) -> EntityCount {
    EntityCount {
        file: file.into(),
        rows,
    }
}

#[test]
fn export_report_output_shape() {
    assert_wire(
        &CommandOutput::ExportReport {
            report: ExportReport {
                path: "/data/out.agentspace".into(),
                size_bytes: 2048,
                projects: vec![ExportedProject {
                    id: ProjectId::new("p1"),
                    name: "shop".into(),
                    rows: vec![count("tasks.jsonl", 3)],
                }],
            },
        },
        json!({
            "type": "export_report",
            "report": {
                "path": "/data/out.agentspace",
                "size_bytes": 2048,
                "projects": [{
                    "id": "p1",
                    "name": "shop",
                    "rows": [{ "file": "tasks.jsonl", "rows": 3 }]
                }]
            }
        }),
    );
}

#[test]
fn archive_preview_output_shape() {
    let preview = ArchivePreview {
        format_version: 1,
        app_version: "0.1.0".into(),
        exported_at: "2026-12-18T10:00:00Z".into(),
        source: ArchiveOrigin {
            device_name: "laptop".into(),
            os: "macos".into(),
        },
        options: options(),
        size_bytes: 4096,
        projects: vec![ProjectPreview {
            id: "p1".into(),
            name: "shop".into(),
            counts: vec![count("tasks.jsonl", 3)],
            id_conflict: true,
            name_conflict: false,
            repos: vec![RepoPreview {
                name: "api".into(),
                remote: Some("git@example.com:o/api.git".into()),
                original_path: "/code/api".into(),
                missing: true,
            }],
            secrets_referenced: vec!["TOKEN".into()],
            secrets_missing: vec!["TOKEN".into()],
            upgrades: vec![FormatUpgrade {
                file: "tasks.jsonl".into(),
                from: 1,
                to: 2,
            }],
        }],
    };
    assert_wire(
        &CommandOutput::ArchivePreview { preview },
        json!({
            "type": "archive_preview",
            "preview": {
                "format_version": 1,
                "app_version": "0.1.0",
                "exported_at": "2026-12-18T10:00:00Z",
                "source": { "device_name": "laptop", "os": "macos" },
                "options": {
                    "include_history": true,
                    "include_index": false,
                    "include_attachments": false
                },
                "size_bytes": 4096,
                "projects": [{
                    "id": "p1",
                    "name": "shop",
                    "counts": [{ "file": "tasks.jsonl", "rows": 3 }],
                    "id_conflict": true,
                    "name_conflict": false,
                    "repos": [{
                        "name": "api",
                        "remote": "git@example.com:o/api.git",
                        "original_path": "/code/api",
                        "missing": true
                    }],
                    "secrets_referenced": ["TOKEN"],
                    "secrets_missing": ["TOKEN"],
                    "upgrades": [{ "file": "tasks.jsonl", "from": 1, "to": 2 }]
                }]
            }
        }),
    );
}

#[test]
fn import_report_output_shape() {
    let report = ImportReport {
        backup: Some("kas-backup.db".into()),
        projects: vec![
            ProjectImportReport {
                source: "p1".into(),
                name: "shop".into(),
                mode: ImportMode::Copy,
                outcome: ProjectOutcome::Imported {
                    project: ProjectId::new("p9"),
                    inserted: vec![count("tasks.jsonl", 3)],
                    kept: Vec::new(),
                },
                repos: vec![
                    RepoReport {
                        name: "api".into(),
                        outcome: RepoOutcome::Linked {
                            path: "/code/api".into(),
                        },
                    },
                    RepoReport {
                        name: "web".into(),
                        outcome: RepoOutcome::Cloned {
                            path: "/code/web".into(),
                        },
                    },
                    RepoReport {
                        name: "docs".into(),
                        outcome: RepoOutcome::Missing,
                    },
                ],
                secrets_missing: vec!["TOKEN".into()],
                warnings: vec!["index rebuild queued".into()],
            },
            ProjectImportReport {
                source: "p2".into(),
                name: "blog".into(),
                mode: ImportMode::Skip,
                outcome: ProjectOutcome::Skipped,
                repos: Vec::new(),
                secrets_missing: Vec::new(),
                warnings: Vec::new(),
            },
            ProjectImportReport {
                source: "p3".into(),
                name: "docs".into(),
                mode: ImportMode::Merge,
                outcome: ProjectOutcome::Failed {
                    message: "boom".into(),
                },
                repos: Vec::new(),
                secrets_missing: Vec::new(),
                warnings: Vec::new(),
            },
        ],
        index_queued: vec![ProjectId::new("p9")],
    };
    let value = serde_json::to_value(CommandOutput::ImportReport { report }).unwrap();
    assert_eq!(value["type"], "import_report");
    assert_eq!(value["report"]["backup"], "kas-backup.db");
    assert_eq!(
        value["report"]["projects"][0]["outcome"],
        json!({
            "type": "imported",
            "project": "p9",
            "inserted": [{ "file": "tasks.jsonl", "rows": 3 }],
            "kept": []
        })
    );
    assert_eq!(
        value["report"]["projects"][0]["repos"][2]["outcome"],
        json!({ "type": "missing" })
    );
    assert_eq!(
        value["report"]["projects"][1]["outcome"],
        json!({ "type": "skipped" })
    );
    assert_eq!(
        value["report"]["projects"][2]["outcome"],
        json!({ "type": "failed", "message": "boom" })
    );
    assert_eq!(value["report"]["index_queued"], json!(["p9"]));
    let back: CommandOutput = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(serde_json::to_value(back).unwrap(), value);
}

#[test]
fn progress_event_shapes() {
    assert_wire(
        &ServerMessage::Event {
            event: Event::ExportProgress {
                project: ProjectId::new("p1"),
                name: "shop".into(),
                index: 1,
                total: 2,
                entity: "tasks.jsonl".into(),
                rows: 500,
                bytes: 1024,
            },
        },
        json!({
            "type": "event",
            "event": {
                "type": "export_progress",
                "project": "p1",
                "name": "shop",
                "index": 1,
                "total": 2,
                "entity": "tasks.jsonl",
                "rows": 500,
                "bytes": 1024
            }
        }),
    );
    assert_wire(
        &ServerMessage::Event {
            event: Event::ImportProgress { done: 1, total: 3 },
        },
        json!({
            "type": "event",
            "event": { "type": "import_progress", "done": 1, "total": 3 }
        }),
    );
}
