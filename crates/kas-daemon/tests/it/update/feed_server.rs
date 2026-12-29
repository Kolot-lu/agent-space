//! A local HTTP server that plays GitHub Releases, plus a builder for signed fake releases.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use axum::Router;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use ed25519_dalek::{Signer, SigningKey};
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};

/// What the server hands out; tests change it between requests.
#[derive(Default, Clone)]
pub(crate) struct Files {
    pub(crate) sums: Vec<u8>,
    pub(crate) signature: Vec<u8>,
    pub(crate) archive: Vec<u8>,
    /// Answer 404 for the latest-manifest files.
    pub(crate) missing_manifest: bool,
    /// Serve an endless archive instead of `archive`.
    pub(crate) endless_archive: bool,
    /// Promise a long archive, send a little and break the connection.
    pub(crate) truncated_archive: bool,
}

pub(crate) struct FeedServer {
    pub(crate) base: String,
}

type Shared = Arc<Mutex<Files>>;

pub(crate) async fn start(files: Files) -> FeedServer {
    let files = Arc::new(Mutex::new(files));
    let app = Router::new()
        .route("/releases/latest/download/{name}", get(small))
        .route("/releases/download/{tag}/{name}", get(archive))
        .with_state(Arc::clone(&files));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind feed");
    let base = format!("http://{}", listener.local_addr().expect("addr"));
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve feed");
    });
    FeedServer { base }
}

async fn small(State(files): State<Shared>, Path(name): Path<String>) -> Response {
    let files = files.lock().unwrap().clone();
    if files.missing_manifest {
        return StatusCode::NOT_FOUND.into_response();
    }
    match name.as_str() {
        "SHA256SUMS" => files.sums.into_response(),
        "SHA256SUMS.sig" => files.signature.into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn archive(
    State(files): State<Shared>,
    Path((_tag, _name)): Path<(String, String)>,
) -> Response {
    let files = files.lock().unwrap().clone();
    if files.endless_archive {
        let chunks = futures_util::stream::iter(
            (0..400).map(|_| Ok::<_, std::io::Error>(vec![0_u8; 1024 * 1024])),
        );
        return Response::builder()
            .header(header::CONTENT_TYPE, "application/octet-stream")
            .body(Body::from_stream(chunks))
            .unwrap();
    }
    if files.truncated_archive {
        let chunks = futures_util::stream::iter([
            Ok(vec![0_u8; 4096]),
            Err(std::io::Error::other("connection cut")),
        ]);
        return Response::builder()
            .header(header::CONTENT_LENGTH, 1_000_000)
            .body(Body::from_stream(chunks))
            .unwrap();
    }
    files.archive.into_response()
}

/// A throwaway signing key; its public half goes into the daemon under test.
pub(crate) fn key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

/// A `.tar.gz` holding one executable `kas` that prints `kas <version>`.
pub(crate) fn archive_with_binary(version: &str) -> Vec<u8> {
    let script = format!("#!/bin/sh\necho \"kas {version}\"\n");
    let mut tar = tar::Builder::new(Vec::new());
    let mut header = tar::Header::new_gnu();
    header.set_size(script.len() as u64);
    header.set_mode(0o755);
    header.set_entry_type(tar::EntryType::Regular);
    header.set_cksum();
    tar.append_data(&mut header, "kas", script.as_bytes())
        .expect("append kas");
    let raw = tar.into_inner().expect("finish tar");
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    std::io::Write::write_all(&mut gz, &raw).expect("gzip");
    gz.finish().expect("finish gzip")
}

/// Files of a release `version` for `triple`, signed by `signer`.
pub(crate) fn release(version: &str, triple: &str, signer: &SigningKey) -> Files {
    let archive = archive_with_binary(version);
    release_of(version, triple, signer, archive)
}

/// Like [`release`] with an archive of the caller's choosing.
pub(crate) fn release_of(
    version: &str,
    triple: &str,
    signer: &SigningKey,
    archive: Vec<u8>,
) -> Files {
    let hash = hex::encode(Sha256::digest(&archive));
    let sums = format!("{hash}  kas-{version}-{triple}.tar.gz\n").into_bytes();
    let signature = signer.sign(&sums).to_bytes().to_vec();
    Files {
        sums,
        signature,
        archive,
        missing_manifest: false,
        endless_archive: false,
        truncated_archive: false,
    }
}
