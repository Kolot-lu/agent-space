//! View-only sessions: every mutating command is refused.

use super::sample::sample;
use super::support::open_paired;
use kas_domain::DevicePermission as Domain;
use kas_protocol::{Command, CommandOutput, ErrorCode, Outcome, RequestId};
use kas_server::testing::{expect_success, send_request};

#[tokio::test]
async fn every_non_read_only_command_is_forbidden_for_a_view_only_device() {
    let (harness, _keys, mut opened) = open_paired(Domain::ViewOnly).await;
    let mut checked = 0u32;
    for (variant, read_only) in Command::CLASSES {
        if *read_only {
            continue;
        }
        checked += 1;
        let command = sample(variant);
        assert_eq!(command.name(), *variant);
        assert!(!command.is_read_only());
        send_request(&mut opened.ws, RequestId(checked), command).await;
        match expect_success(&mut opened.ws, RequestId(checked)).await {
            Outcome::Failure { error } => {
                assert_eq!(error.code, ErrorCode::Forbidden, "{variant}");
            }
            Outcome::Success { .. } => panic!("{variant} ran in a view-only session"),
        }
    }
    assert!(checked > 100, "table looks too small: {checked}");
    let rows = harness.remote.list_audit(1000, None).await.expect("audit");
    assert_eq!(rows.len(), checked as usize);
}

#[tokio::test]
async fn view_only_devices_can_still_read() {
    let (_harness, _keys, mut opened) = open_paired(Domain::ViewOnly).await;
    send_request(&mut opened.ws, RequestId(1), Command::ListProjects).await;
    assert!(matches!(
        expect_success(&mut opened.ws, RequestId(1)).await,
        Outcome::Success {
            output: CommandOutput::Projects { .. }
        }
    ));
}

#[tokio::test]
async fn permission_change_applies_to_a_live_session() {
    let (harness, keys, mut opened) = open_paired(Domain::Full).await;
    harness
        .remote
        .set_permission(&keys.public_key(), Domain::ViewOnly)
        .await
        .expect("downgrade");
    let command = sample("CreatePairingCode");
    send_request(&mut opened.ws, RequestId(1), command).await;
    match expect_success(&mut opened.ws, RequestId(1)).await {
        Outcome::Failure { error } => assert_eq!(error.code, ErrorCode::Forbidden),
        Outcome::Success { .. } => panic!("downgrade ignored"),
    }
}

async fn call(ws: &mut kas_server::testing::WsStream, id: u32, command: Command) -> Outcome {
    send_request(ws, RequestId(id), command).await;
    expect_success(ws, RequestId(id)).await
}

async fn first_template(ws: &mut kas_server::testing::WsStream, id: u32) -> String {
    let Outcome::Success {
        output: CommandOutput::Templates { templates },
    } = call(ws, id, Command::ListTemplates).await
    else {
        panic!("expected Templates");
    };
    assert_eq!(templates.len(), 2);
    templates[0].id.clone()
}

#[tokio::test]
async fn view_only_devices_read_templates_but_cannot_change_them() {
    let (_harness, _keys, mut opened) = open_paired(Domain::ViewOnly).await;
    let ws = &mut opened.ws;
    let id = first_template(ws, 1).await;
    assert!(matches!(
        call(
            ws,
            3,
            Command::GetTemplate {
                template: id.clone()
            }
        )
        .await,
        Outcome::Success { .. }
    ));
    let project = kas_protocol::ProjectId::new("00000000-0000-0000-0000-000000000001");
    let outcome = call(
        ws,
        4,
        Command::PreviewTemplate {
            template: id.clone(),
            project: project.clone(),
        },
    )
    .await;
    if let Outcome::Failure { error } = &outcome {
        assert_ne!(error.code, ErrorCode::Forbidden);
    }
    let forbidden = [
        Command::ImportTemplate {
            source: kas_protocol::TemplateSourceDto::File { path: "/x".into() },
        },
        Command::ExportProjectTemplate {
            project: project.clone(),
            name: "n".into(),
            description: String::new(),
            path: "/x".into(),
        },
        Command::ApplyTemplate {
            template: id.clone(),
            project,
        },
        Command::RemoveTemplate { template: id },
    ];
    for (n, command) in forbidden.into_iter().enumerate() {
        let Outcome::Failure { error } =
            call(ws, 10 + u32::try_from(n).unwrap_or(0), command).await
        else {
            panic!("mutating template command ran in a view-only session");
        };
        assert_eq!(error.code, ErrorCode::Forbidden);
    }
}

#[tokio::test]
async fn view_only_devices_download_but_cannot_upload() {
    let (harness, _keys, mut opened) = open_paired(Domain::ViewOnly).await;
    let project = kas_domain::ProjectId::from_uuid(uuid::Uuid::from_u128(7));
    let attachment = kas_app::AttachmentService::new(harness.deps.clone())
        .add_bytes(project, "note.txt".into(), None, b"shared note".to_vec())
        .await
        .expect("seed attachment");
    let stored =
        harness
            .deps
            .attachment_files
            .path(project, attachment.sha256(), attachment.name());
    harness.transfer_files.put_file(stored, b"shared note");

    let ws = &mut opened.ws;
    let begin = Command::BeginDownload {
        source: kas_protocol::DownloadSource::Attachment {
            id: kas_protocol::AttachmentId::new(attachment.id().to_string()),
        },
    };
    let Outcome::Success {
        output: CommandOutput::Download { download },
    } = call(ws, 1, begin).await
    else {
        panic!("download was refused for a view-only device");
    };
    let chunk = Command::DownloadChunk {
        download: download.download.clone(),
        offset: 0,
    };
    assert!(matches!(
        call(ws, 2, chunk).await,
        Outcome::Success {
            output: CommandOutput::DownloadChunk { eof: true, .. }
        }
    ));
    let finish = Command::FinishDownload {
        download: download.download,
    };
    assert!(matches!(call(ws, 3, finish).await, Outcome::Success { .. }));

    let upload = kas_protocol::UploadId::new("00000000-0000-0000-0000-000000000001");
    let uploads = [
        Command::BeginUpload {
            project: kas_protocol::ProjectId::new(project.to_string()),
            name: "a.bin".into(),
            mime: None,
            size: 1,
            sha256: "0".repeat(64),
        },
        Command::UploadChunk {
            upload: upload.clone(),
            offset: 0,
            data: kas_protocol::SensitiveString::new("AA=="),
        },
        Command::FinishUpload {
            upload: upload.clone(),
        },
        Command::CancelUpload { upload },
    ];
    for (n, command) in uploads.into_iter().enumerate() {
        let Outcome::Failure { error } =
            call(ws, 10 + u32::try_from(n).unwrap_or(0), command).await
        else {
            panic!("upload command ran in a view-only session");
        };
        assert_eq!(error.code, ErrorCode::Forbidden);
    }
}
