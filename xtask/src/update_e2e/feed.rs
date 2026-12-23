//! A local HTTP server that plays GitHub Releases, plus the signing of its checksum list.

use super::{Result, io_error};
use ed25519_dalek::{Signer, SigningKey};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// One file the server hands out.
#[derive(Clone)]
pub(super) struct Served {
    body: Vec<u8>,
    /// A `Content-Length` that differs from the body (an archive claimed to be huge).
    claimed_len: Option<u64>,
}

type Files = Arc<Mutex<HashMap<String, Served>>>;

/// A signed release: the archive name and bytes the checksum list refers to.
pub(super) struct Release {
    pub(super) name: String,
    pub(super) archive: Vec<u8>,
    /// Hash written into the list; the real one when `None`.
    pub(super) listed_hash: Option<String>,
    pub(super) claimed_len: Option<u64>,
}

impl Release {
    pub(super) fn new(name: String, archive: Vec<u8>) -> Self {
        Self {
            name,
            archive,
            listed_hash: None,
            claimed_len: None,
        }
    }
}

/// How the checksum list is signed.
pub(super) enum Signing<'a> {
    Key(&'a SigningKey),
    /// The right key, but one bit of the signature is flipped.
    Tampered(&'a SigningKey),
}

/// The running server. Files are replaced between scenarios with [`Feed::publish`].
pub(super) struct Feed {
    addr: SocketAddr,
    files: Files,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Feed {
    pub(super) fn start() -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(io_error)?;
        listener.set_nonblocking(true).map_err(io_error)?;
        let addr = listener.local_addr().map_err(io_error)?;
        let files = Files::default();
        let stop = Arc::new(AtomicBool::new(false));
        let (served, halt) = (Arc::clone(&files), Arc::clone(&stop));
        let thread = std::thread::spawn(move || accept_loop(&listener, &served, &halt));
        Ok(Self {
            addr,
            files,
            stop,
            thread: Some(thread),
        })
    }

    /// `http://127.0.0.1:<port>`, the value of `KAS_UPDATE_FEED`.
    pub(super) fn base(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// Replaces everything the server serves with a signed list of `releases`.
    pub(super) fn publish(&self, releases: &[Release], signing: &Signing<'_>) {
        let mut sums = String::new();
        let mut files = HashMap::new();
        for release in releases {
            let hash = release
                .listed_hash
                .clone()
                .unwrap_or_else(|| sha256_hex(&release.archive));
            let _ = writeln!(sums, "{hash}  {}", release.name);
            files.insert(
                release.name.clone(),
                Served {
                    body: release.archive.clone(),
                    claimed_len: release.claimed_len,
                },
            );
        }
        let signature = match signing {
            Signing::Key(key) => key.sign(sums.as_bytes()).to_bytes(),
            Signing::Tampered(key) => {
                let mut bytes = key.sign(sums.as_bytes()).to_bytes();
                bytes[0] ^= 1;
                bytes
            }
        };
        for (name, body) in [
            ("SHA256SUMS", sums.into_bytes()),
            ("SHA256SUMS.sig", signature.to_vec()),
        ] {
            files.insert(
                name.to_owned(),
                Served {
                    body,
                    claimed_len: None,
                },
            );
        }
        if let Ok(mut current) = self.files.lock() {
            *current = files;
        }
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Lower-case hex SHA-256.
pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn accept_loop(listener: &TcpListener, files: &Files, stop: &AtomicBool) {
    while !stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                let files = Arc::clone(files);
                std::thread::spawn(move || answer(stream, &files));
            }
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

/// Answers one request; the last path segment names the file.
fn answer(mut stream: TcpStream, files: &Files) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut head = Vec::new();
    let mut chunk = [0_u8; 1024];
    while !head.windows(4).any(|w| w == b"\r\n\r\n") && head.len() < 8192 {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => head.extend_from_slice(&chunk[..n]),
        }
    }
    let text = String::from_utf8_lossy(&head);
    let path = text.split_whitespace().nth(1).unwrap_or("");
    let name = path.rsplit('/').next().unwrap_or("");
    let served = files.lock().ok().and_then(|files| files.get(name).cloned());
    let _ = match served {
        Some(file) => {
            let length = file.claimed_len.unwrap_or(file.body.len() as u64);
            let header =
                format!("HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n");
            stream
                .write_all(header.as_bytes())
                .and_then(|()| stream.write_all(&file.body))
        }
        None => stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
    };
}
