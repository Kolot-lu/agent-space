//! Chunked transfer on the real stack: SQLite rows, part files and attachments on disk.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_app::TransferFiles;
use kas_protocol::{
    Command, CommandOutput, DownloadDto, DownloadSource, Outcome, RequestId, SensitiveString,
    UploadDto,
};
use kas_server::testing::{WsStream, expect_success, send_request};
use std::path::Path;

const MIB: usize = 1024 * 1024;

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard base64 with padding; this crate has no base64 dependency.
fn b64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for group in bytes.chunks(3) {
        let n = group.iter().enumerate().fold(0_u32, |acc, (i, byte)| {
            acc | (u32::from(*byte) << (16 - 8 * i))
        });
        for i in 0..4 {
            if i <= group.len() {
                out.push(char::from(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn unb64(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut acc = 0_u32;
    let mut bits = 0;
    for ch in text.bytes().filter(|b| *b != b'=') {
        let value = ALPHABET.iter().position(|a| *a == ch).expect("alphabet");
        acc = (acc << 6) | u32::try_from(value).unwrap();
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((acc >> bits) & 0xff).unwrap());
        }
    }
    out
}

async fn call(ws: &mut WsStream, id: u32, command: Command) -> CommandOutput {
    send_request(ws, RequestId(id), command).await;
    match expect_success(ws, RequestId(id)).await {
        Outcome::Success { output } => output,
        Outcome::Failure { error } => panic!("command failed: {error:?}"),
    }
}

async fn upload(ws: &mut WsStream, id: u32, command: Command) -> UploadDto {
    match call(ws, id, command).await {
        CommandOutput::Upload { upload } => upload,
        other => panic!("expected Upload, got {other:?}"),
    }
}

async fn sha256(path: &Path) -> String {
    let scratch = tempfile::tempdir().expect("scratch");
    let files = kas_runtime::FsTransferFiles::new(scratch.path()).expect("files");
    files.hash_file(path).await.expect("hash").sha256
}

async fn fetch(ws: &mut WsStream, id: u32, source: DownloadSource) -> (DownloadDto, Vec<u8>) {
    let CommandOutput::Download { download } =
        call(ws, id, Command::BeginDownload { source }).await
    else {
        panic!("expected Download");
    };
    let mut bytes = Vec::new();
    loop {
        let chunk = Command::DownloadChunk {
            download: download.download.clone(),
            offset: bytes.len() as u64,
        };
        let CommandOutput::DownloadChunk { data, eof } = call(ws, id, chunk).await else {
            panic!("expected DownloadChunk");
        };
        bytes.extend(unb64(&data));
        if eof {
            break;
        }
    }
    let finish = Command::FinishDownload {
        download: download.download.clone(),
    };
    assert!(matches!(call(ws, id, finish).await, CommandOutput::Done));
    (download, bytes)
}

#[tokio::test]
async fn upload_resume_and_download_on_the_real_stack() {
    let mut fx = crate::common::connect_coordinator_relay(
        "Transfers",
        "transfer-token",
        "00000000-0000-0000-0000-0000000000cc",
    )
    .await;
    let project = fx.project_id.clone();
    let data: Vec<u8> = (0..(5 * MIB / 2))
        .map(|n| u8::try_from(n % 253).unwrap())
        .collect();
    let source = fx.data.path().join("source.bin");
    std::fs::write(&source, &data).unwrap();
    let sha = sha256(&source).await;

    let begin = |size: usize| Command::BeginUpload {
        project: project.clone(),
        name: "big.bin".into(),
        mime: None,
        size: size as u64,
        sha256: sha.clone(),
    };
    let started = upload(&mut fx.ws, 1, begin(data.len())).await;
    assert_eq!(started.received, 0);
    let chunk = |offset: usize, end: usize| Command::UploadChunk {
        upload: started.upload.clone(),
        offset: offset as u64,
        data: SensitiveString::new(b64(&data[offset..end])),
    };
    upload(&mut fx.ws, 2, chunk(0, MIB)).await;
    let part = fx
        .data
        .path()
        .join("projects")
        .join(project.as_str())
        .join("attachments")
        .join("partial")
        .join(started.upload.as_str());
    assert_eq!(std::fs::metadata(&part).unwrap().len(), MIB as u64);

    let resumed = upload(&mut fx.ws, 3, begin(data.len())).await;
    assert_eq!(
        (&resumed.upload, resumed.received),
        (&started.upload, MIB as u64)
    );
    upload(&mut fx.ws, 4, chunk(MIB, 2 * MIB)).await;
    upload(&mut fx.ws, 5, chunk(2 * MIB, data.len())).await;
    let finish = Command::FinishUpload {
        upload: started.upload.clone(),
    };
    let CommandOutput::Attachment { attachment } = call(&mut fx.ws, 6, finish).await else {
        panic!("expected Attachment");
    };
    assert!(!part.exists(), "the part was renamed into the store");
    let stored = fx
        .data
        .path()
        .join("projects")
        .join(project.as_str())
        .join("attachments")
        .join(&sha)
        .join("big.bin");
    assert_eq!(std::fs::read(&stored).unwrap(), data);

    let (info, bytes) = fetch(
        &mut fx.ws,
        7,
        DownloadSource::Attachment {
            id: attachment.id.clone(),
        },
    )
    .await;
    assert_eq!((bytes == data, info.sha256.as_str()), (true, sha.as_str()));

    std::fs::create_dir_all(fx.git.path().join("docs")).unwrap();
    std::fs::write(fx.git.path().join("docs/a.txt"), b"abc").unwrap();
    let (folder, zipped) = fetch(
        &mut fx.ws,
        8,
        DownloadSource::ProjectPath {
            project: project.clone(),
            path: "docs".into(),
        },
    )
    .await;
    assert_eq!(folder.name, "docs.zip");
    assert_eq!(&zipped[..4], b"PK\x03\x04");
    assert_eq!(zipped.len() as u64, folder.size);
    let received = fx.data.path().join("received.zip");
    std::fs::write(&received, &zipped).unwrap();
    assert_eq!(sha256(&received).await, folder.sha256);
}
