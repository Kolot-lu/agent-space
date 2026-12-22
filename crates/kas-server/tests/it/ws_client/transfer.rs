//! Chunked upload (with resume across a dropped socket) and download over `/ui`.

use super::*;
use kas_app::TransferFiles;
use kas_protocol::{DownloadDto, DownloadSource, SensitiveString, UploadDto};
use kas_server::testing::WsStream;

const MIB: usize = 1024 * 1024;
const TOKEN: &str = "secret";

fn payload(len: usize) -> Vec<u8> {
    (0..len)
        .map(|n| u8::try_from((n * 7 + n / 251) % 256).unwrap())
        .collect()
}

fn b64(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn unb64(text: &str) -> Vec<u8> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(text)
        .expect("base64")
}

async fn sha256_of(harness: &UiHarness, bytes: &[u8]) -> String {
    let path = std::path::PathBuf::from("/hash-probe");
    harness.transfer_files.put_file(path.clone(), bytes);
    harness
        .transfer_files
        .hash_file(&path)
        .await
        .unwrap()
        .sha256
}

async fn call(ws: &mut WsStream, id: u32, command: Command) -> Outcome {
    send_request(ws, RequestId(id), command).await;
    expect_success(ws, RequestId(id)).await
}

async fn upload_state(ws: &mut WsStream, id: u32, command: Command) -> UploadDto {
    match call(ws, id, command).await {
        Outcome::Success {
            output: CommandOutput::Upload { upload },
        } => upload,
        other => panic!("expected Upload, got {other:?}"),
    }
}

fn begin(project: &kas_protocol::ProjectId, size: usize, sha256: &str) -> Command {
    Command::BeginUpload {
        project: project.clone(),
        name: "big.bin".into(),
        mime: None,
        size: size as u64,
        sha256: sha256.into(),
    }
}

async fn send_chunk(
    ws: &mut WsStream,
    id: u32,
    upload: &kas_protocol::UploadId,
    offset: usize,
    data: &[u8],
) -> UploadDto {
    let command = Command::UploadChunk {
        upload: upload.clone(),
        offset: offset as u64,
        data: SensitiveString::new(b64(data)),
    };
    upload_state(ws, id, command).await
}

async fn reconnect(harness: &UiHarness) -> WsStream {
    let mut ws = connect(&harness.url).await;
    send_client(&mut ws, &hello(TOKEN, PROTOCOL_VERSION)).await;
    expect_welcome(&mut ws).await;
    ws
}

#[tokio::test]
async fn upload_resumes_after_the_socket_drops_and_hashes_match() {
    let (mut ws, harness, _git, agent) = connect_with_idle_agent(TOKEN).await;
    let project = agent.project_id.clone();
    let data = payload(3 * MIB);
    let sha = sha256_of(&harness, &data).await;

    let started = upload_state(&mut ws, 1, begin(&project, data.len(), &sha)).await;
    assert_eq!((started.received, started.chunk_bytes), (0, 1_048_576));
    assert!(started.attachment.is_none());
    let first = send_chunk(&mut ws, 2, &started.upload, 0, &data[..MIB]).await;
    assert_eq!(first.received, MIB as u64);
    let half = send_chunk(&mut ws, 3, &started.upload, MIB, &data[MIB..MIB + MIB / 2]).await;
    assert_eq!(half.received, (MIB + MIB / 2) as u64);
    drop(ws);

    let mut ws = reconnect(&harness).await;
    let resumed = upload_state(&mut ws, 1, begin(&project, data.len(), &sha)).await;
    assert_eq!(resumed.upload, started.upload);
    assert_eq!(resumed.received, half.received);

    let from = usize::try_from(resumed.received).unwrap();
    let next = send_chunk(&mut ws, 2, &resumed.upload, from, &data[from..2 * MIB]).await;
    assert_eq!(next.received, (2 * MIB) as u64);
    send_chunk(&mut ws, 3, &resumed.upload, 2 * MIB, &data[2 * MIB..]).await;

    let Outcome::Success {
        output: CommandOutput::Attachment { attachment },
    } = call(
        &mut ws,
        4,
        Command::FinishUpload {
            upload: resumed.upload.clone(),
        },
    )
    .await
    else {
        panic!("expected Attachment");
    };
    assert_eq!(attachment.name, "big.bin");
    assert_eq!(attachment.size, data.len() as u64);

    // The same content again is a duplicate: nothing to send.
    let again = upload_state(&mut ws, 5, begin(&project, data.len(), &sha)).await;
    assert_eq!(again.attachment.map(|a| a.id), Some(attachment.id.clone()));

    let info = download_info(
        &mut ws,
        6,
        DownloadSource::Attachment {
            id: attachment.id.clone(),
        },
    )
    .await;
    assert_eq!(
        (info.size, info.sha256.as_str()),
        (data.len() as u64, sha.as_str())
    );
    assert_eq!(read_all(&mut ws, 7, &info).await, data);
    finish_download(&mut ws, 99, &info).await;
}

#[tokio::test]
async fn wrong_offset_conflicts_and_bad_input_is_refused() {
    let (mut ws, harness, _git, agent) = connect_with_idle_agent(TOKEN).await;
    let data = payload(MIB + 5);
    let sha = sha256_of(&harness, &data).await;
    let started = upload_state(&mut ws, 1, begin(&agent.project_id, data.len(), &sha)).await;
    send_chunk(&mut ws, 2, &started.upload, 0, &data[..MIB]).await;

    let stale = Command::UploadChunk {
        upload: started.upload.clone(),
        offset: 0,
        data: SensitiveString::new(b64(b"xx")),
    };
    let Outcome::Failure { error } = call(&mut ws, 3, stale).await else {
        panic!("wrong offset must fail");
    };
    assert_eq!(error.code, ErrorCode::AlreadyExists);
    assert_eq!(error.message, format!("expected offset {MIB}"));

    let bad = Command::UploadChunk {
        upload: started.upload.clone(),
        offset: MIB as u64,
        data: SensitiveString::new("!!!"),
    };
    let Outcome::Failure { error } = call(&mut ws, 4, bad).await else {
        panic!("bad base64 must fail");
    };
    assert_eq!(error.code, ErrorCode::BadRequest);

    let early = Command::FinishUpload {
        upload: started.upload.clone(),
    };
    let Outcome::Failure { error } = call(&mut ws, 5, early).await else {
        panic!("incomplete finish must fail");
    };
    assert_eq!(error.code, ErrorCode::BadRequest);

    let junk = Command::CancelUpload {
        upload: kas_protocol::UploadId::new("not-a-uuid"),
    };
    let Outcome::Failure { error } = call(&mut ws, 6, junk).await else {
        panic!("bad id must fail");
    };
    assert_eq!(error.code, ErrorCode::BadRequest);

    let cancel = Command::CancelUpload {
        upload: started.upload.clone(),
    };
    assert!(matches!(
        call(&mut ws, 7, cancel.clone()).await,
        Outcome::Success { .. }
    ));
    let Outcome::Failure { error } = call(&mut ws, 8, cancel).await else {
        panic!("second cancel must fail");
    };
    assert_eq!(error.code, ErrorCode::NotFound);
}

async fn download_info(ws: &mut WsStream, id: u32, source: DownloadSource) -> DownloadDto {
    match call(ws, id, Command::BeginDownload { source }).await {
        Outcome::Success {
            output: CommandOutput::Download { download },
        } => download,
        other => panic!("expected Download, got {other:?}"),
    }
}

async fn read_all(ws: &mut WsStream, id: u32, info: &DownloadDto) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let command = Command::DownloadChunk {
            download: info.download.clone(),
            offset: out.len() as u64,
        };
        let Outcome::Success {
            output: CommandOutput::DownloadChunk { data, eof },
        } = call(ws, id, command).await
        else {
            panic!("expected DownloadChunk");
        };
        out.extend_from_slice(&unb64(&data));
        if eof {
            return out;
        }
    }
}

async fn finish_download(ws: &mut WsStream, id: u32, info: &DownloadDto) {
    let command = Command::FinishDownload {
        download: info.download.clone(),
    };
    assert!(matches!(
        call(ws, id, command).await,
        Outcome::Success {
            output: CommandOutput::Done
        }
    ));
}

#[tokio::test]
async fn project_file_and_folder_download_round_trip() {
    let (mut ws, harness, _git, agent) = connect_with_idle_agent(TOKEN).await;
    let project = agent.project_id.clone();
    let root = load_project(&harness, &project).await.root().to_path_buf();
    let note = payload(MIB + 123);
    harness
        .transfer_files
        .put_file(root.join("docs/note.bin"), &note);
    harness.transfer_files.put_dir(root.join("docs"));

    let file = download_info(
        &mut ws,
        1,
        DownloadSource::ProjectPath {
            project: project.clone(),
            path: "docs/note.bin".into(),
        },
    )
    .await;
    assert_eq!(
        (file.name.as_str(), file.size),
        ("note.bin", note.len() as u64)
    );
    let bytes = read_all(&mut ws, 2, &file).await;
    assert_eq!(bytes, note);
    assert_eq!(sha256_of(&harness, &bytes).await, file.sha256);
    finish_download(&mut ws, 3, &file).await;

    let folder = download_info(
        &mut ws,
        4,
        DownloadSource::ProjectPath {
            project: project.clone(),
            path: "docs".into(),
        },
    )
    .await;
    assert_eq!(folder.name, "docs.zip");
    let zipped = read_all(&mut ws, 5, &folder).await;
    assert_eq!(zipped.len() as u64, folder.size);
    assert_eq!(sha256_of(&harness, &zipped).await, folder.sha256);
    finish_download(&mut ws, 6, &folder).await;

    let escape = Command::BeginDownload {
        source: DownloadSource::ProjectPath {
            project,
            path: "../secret".into(),
        },
    };
    let Outcome::Failure { error } = call(&mut ws, 7, escape).await else {
        panic!("escape must fail");
    };
    assert_eq!(error.code, ErrorCode::BadRequest);
    assert_eq!(error.message, "Path is outside the project");
}
