//! `HttpArtifactFetcher` against a local axum server on 127.0.0.1.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use axum::Router;
use axum::body::Bytes;
use axum::extract::Path;
use axum::http::header::USER_AGENT;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::get;
use kas_app::{
    Artifact, ArtifactFetcher, CancelFlag, InstallProgress, InstallStep, Unpack, Verify,
};
use kas_runtime::HttpArtifactFetcher;
use sha2::{Digest, Sha256};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

async fn spawn_fixture() -> SocketAddr {
    let good = Bytes::from_static(b"hello-provider");
    let app = Router::new()
        .route("/good", get(move || async move { (StatusCode::OK, good) }))
        .route(
            "/wrong-sum",
            get(|| async { (StatusCode::OK, Bytes::from_static(b"nope")) }),
        )
        .route(
            "/wrong-size",
            get(|| async { (StatusCode::OK, Bytes::from_static(b"tiny")) }),
        )
        .route(
            "/slow",
            get(|| async {
                let mut out = Vec::new();
                for _ in 0..40 {
                    out.extend_from_slice(b"x");
                    tokio::time::sleep(Duration::from_millis(25)).await;
                }
                (StatusCode::OK, Bytes::from(out))
            }),
        )
        .route(
            "/user-agent",
            get(|headers: HeaderMap| async move {
                headers
                    .get(USER_AGENT)
                    .and_then(|value| value.to_str().ok())
                    .unwrap_or_default()
                    .to_owned()
            }),
        )
        .route(
            "/cursor-package",
            get(|| async { (StatusCode::OK, Bytes::from(cursor_package())) }),
        )
        .route(
            "/text/{name}",
            get(|Path(name): Path<String>| async move { format!("text-{name}") }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve");
    });
    addr
}

/// An archive laid out like Cursor's agent package: one top folder with the script and `node`.
fn cursor_package() -> Vec<u8> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut builder = tar::Builder::new(gz);
    for name in [
        "dist-package/cursor-agent",
        "dist-package/node",
        "dist-package/index.js",
    ] {
        let mut header = tar::Header::new_gnu();
        header.set_size(name.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        builder
            .append_data(&mut header, name, name.as_bytes())
            .expect("append");
    }
    builder.into_inner().expect("tar").finish().expect("gzip")
}

fn good_digest() -> String {
    let digest = hex::encode(Sha256::digest(b"hello-provider"));
    assert_eq!(
        digest,
        "b03a4bfc27017fc33857598a9e3de32b37031a6ab3eb2b810c0bc428efba6b7b"
    );
    digest
}

fn progress_log() -> (
    Arc<Mutex<Vec<InstallProgress>>>,
    impl Fn(InstallProgress) + Send + Sync + 'static,
) {
    let progress = Arc::new(Mutex::new(Vec::new()));
    let progress_cb = {
        let progress = Arc::clone(&progress);
        move |sample: InstallProgress| {
            progress.lock().unwrap().push(sample);
        }
    };
    (progress, progress_cb)
}

/// The GitHub API refuses requests that do not say who asks.
#[tokio::test]
async fn requests_name_kas_as_the_user_agent() {
    let addr = spawn_fixture().await;
    let fetcher = HttpArtifactFetcher::new_localhost_http().expect("client");

    let agent = fetcher
        .get_text(&url(addr, "/user-agent"))
        .await
        .expect("text");

    assert!(agent.starts_with("kas/"), "{agent:?}");
}

#[tokio::test]
async fn downloads_with_checksum_and_reports_progress() {
    let addr = spawn_fixture().await;
    let fetcher = HttpArtifactFetcher::new_localhost_http().expect("client");
    let dir = tempfile::tempdir().expect("dir");
    let (progress, progress_cb) = progress_log();
    fetcher
        .fetch(
            &Artifact {
                url: url(addr, "/good"),
                size: Some(b"hello-provider".len() as u64),
                verify: Verify::Sha256(good_digest()),
                unpack: Unpack::Executable,
                dest: "bin".into(),
            },
            dir.path(),
            &progress_cb,
            &CancelFlag::new(),
        )
        .await
        .expect("good fetch");
    assert!(dir.path().join("bin").is_file());
    assert!(
        progress
            .lock()
            .unwrap()
            .iter()
            .any(|sample| sample.step == InstallStep::Download && sample.done_bytes > 0)
    );
}

/// The top folder of an archive is kept, so a plan must name its entry inside it.
#[tokio::test]
async fn an_archive_keeps_its_top_folder() {
    let addr = spawn_fixture().await;
    let fetcher = HttpArtifactFetcher::new_localhost_http().expect("client");
    let dir = tempfile::tempdir().expect("dir");
    fetcher
        .fetch(
            &Artifact {
                url: url(addr, "/cursor-package"),
                size: None,
                verify: Verify::HttpsOnly,
                unpack: Unpack::TarGz,
                dest: "cursor-agent".into(),
            },
            dir.path(),
            &(|_: InstallProgress| {}),
            &CancelFlag::new(),
        )
        .await
        .expect("fetch");
    let package = dir.path().join("dist-package");
    assert!(package.join("cursor-agent").is_file());
    assert!(
        package.join("node").is_file(),
        "the script stays next to its node"
    );
    assert!(!dir.path().join("cursor-agent").exists());
}

#[tokio::test]
async fn rejects_wrong_checksum_and_size() {
    let addr = spawn_fixture().await;
    let fetcher = HttpArtifactFetcher::new_localhost_http().expect("client");
    let dir = tempfile::tempdir().expect("dir");
    let (_, progress_cb) = progress_log();
    assert!(
        fetcher
            .fetch(
                &Artifact {
                    url: url(addr, "/wrong-sum"),
                    size: None,
                    verify: Verify::Sha256(good_digest()),
                    unpack: Unpack::Executable,
                    dest: "bad".into(),
                },
                dir.path(),
                &progress_cb,
                &CancelFlag::new(),
            )
            .await
            .is_err()
    );
    assert!(
        fetcher
            .fetch(
                &Artifact {
                    url: url(addr, "/wrong-size"),
                    size: Some(999),
                    verify: Verify::HttpsOnly,
                    unpack: Unpack::Executable,
                    dest: "size".into(),
                },
                dir.path(),
                &progress_cb,
                &CancelFlag::new(),
            )
            .await
            .is_err()
    );
}

#[tokio::test]
async fn cancel_aborts_slow_download_and_get_text_works() {
    let addr = spawn_fixture().await;
    let fetcher = HttpArtifactFetcher::new_localhost_http().expect("client");
    let dir = tempfile::tempdir().expect("dir");
    let cancel = CancelFlag::new();
    let cancel_flag = cancel.clone();
    let fetch = tokio::spawn({
        let dir = dir.path().to_path_buf();
        async move {
            let fetcher = HttpArtifactFetcher::new_localhost_http().expect("client");
            fetcher
                .fetch(
                    &Artifact {
                        url: url(addr, "/slow"),
                        size: None,
                        verify: Verify::HttpsOnly,
                        unpack: Unpack::Executable,
                        dest: "slow".into(),
                    },
                    &dir,
                    &(|_: InstallProgress| {}),
                    &cancel_flag,
                )
                .await
        }
    });
    tokio::time::sleep(Duration::from_millis(80)).await;
    cancel.cancel();
    assert!(fetch.await.expect("join").is_err());
    let text = fetcher
        .get_text(&url(addr, "/text/hi"))
        .await
        .expect("text");
    assert_eq!(text, "text-hi");
}

fn url(addr: SocketAddr, path: &str) -> String {
    format!("http://{addr}{path}")
}
