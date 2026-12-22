//! Wire-format tests: chunked transfer.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

fn request(id: u32, command: Command) -> ClientMessage {
    ClientMessage::Request {
        id: RequestId(id),
        command,
    }
}

#[test]
fn upload_commands_round_trip_and_hide_chunk_bytes_in_debug() {
    let begin = request(
        1,
        Command::BeginUpload {
            project: ProjectId::new("p1"),
            name: "big.bin".into(),
            mime: None,
            size: 3,
            sha256: "ab".repeat(32),
        },
    );
    assert_wire(
        &begin,
        json!({
            "type": "request", "id": 1,
            "command": {
                "type": "begin_upload", "project": "p1", "name": "big.bin",
                "size": 3, "sha256": "ab".repeat(32)
            }
        }),
    );
    let chunk = request(
        2,
        Command::UploadChunk {
            upload: UploadId::new("u1"),
            offset: 1_048_576,
            data: SensitiveString::new("AAAA"),
        },
    );
    assert_wire(
        &chunk,
        json!({
            "type": "request", "id": 2,
            "command": { "type": "upload_chunk", "upload": "u1", "offset": 1_048_576, "data": "AAAA" }
        }),
    );
    assert!(!format!("{chunk:?}").contains("AAAA"));
    for (id, command, name) in [
        (
            3,
            Command::FinishUpload {
                upload: UploadId::new("u1"),
            },
            "finish_upload",
        ),
        (
            4,
            Command::CancelUpload {
                upload: UploadId::new("u1"),
            },
            "cancel_upload",
        ),
    ] {
        assert_wire(
            &request(id, command),
            json!({
                "type": "request", "id": id,
                "command": { "type": name, "upload": "u1" }
            }),
        );
    }
}

#[test]
fn download_commands_round_trip() {
    let by_attachment = request(
        5,
        Command::BeginDownload {
            source: DownloadSource::Attachment {
                id: AttachmentId::new("a1"),
            },
        },
    );
    assert_wire(
        &by_attachment,
        json!({
            "type": "request", "id": 5,
            "command": {
                "type": "begin_download",
                "source": { "type": "attachment", "id": "a1" }
            }
        }),
    );
    let by_path = request(
        6,
        Command::BeginDownload {
            source: DownloadSource::ProjectPath {
                project: ProjectId::new("p1"),
                path: "docs".into(),
            },
        },
    );
    assert_wire(
        &by_path,
        json!({
            "type": "request", "id": 6,
            "command": {
                "type": "begin_download",
                "source": { "type": "project_path", "project": "p1", "path": "docs" }
            }
        }),
    );
    assert_wire(
        &request(
            7,
            Command::DownloadChunk {
                download: DownloadId::new("d1"),
                offset: 0,
            },
        ),
        json!({
            "type": "request", "id": 7,
            "command": { "type": "download_chunk", "download": "d1", "offset": 0 }
        }),
    );
    assert_wire(
        &request(
            8,
            Command::FinishDownload {
                download: DownloadId::new("d1"),
            },
        ),
        json!({
            "type": "request", "id": 8,
            "command": { "type": "finish_download", "download": "d1" }
        }),
    );
}

#[test]
fn transfer_outputs_round_trip() {
    let upload = CommandOutput::Upload {
        upload: UploadDto {
            upload: UploadId::new("u1"),
            received: 5,
            chunk_bytes: 1_048_576,
            attachment: None,
        },
    };
    assert_wire(
        &upload,
        json!({ "type": "upload", "upload": { "upload": "u1", "received": 5, "chunk_bytes": 1_048_576 } }),
    );
    let download = CommandOutput::Download {
        download: DownloadDto {
            download: DownloadId::new("d1"),
            name: "docs.zip".into(),
            size: 9,
            sha256: "cd".repeat(32),
        },
    };
    assert_wire(
        &download,
        json!({
            "type": "download",
            "download": { "download": "d1", "name": "docs.zip", "size": 9, "sha256": "cd".repeat(32) }
        }),
    );
    let chunk = CommandOutput::DownloadChunk {
        data: "AAAA".into(),
        eof: true,
    };
    assert_wire(
        &chunk,
        json!({ "type": "download_chunk", "data": "AAAA", "eof": true }),
    );
}
