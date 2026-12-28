//! Streaming HTTPS downloads with progress, cancel and verification.

use super::unpack::{place_executable, unpack_archive, unpack_one_file};
use crate::RuntimeError;
use crate::archive::ArchiveFormat;
use futures_util::StreamExt;
use kas_app::{
    AppResult, Artifact, ArtifactFetcher, CancelFlag, InstallProgress, InstallStep, Unpack, Verify,
};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;

/// The GitHub API answers 403 to a request without a user agent.
fn client_builder() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .use_rustls_tls()
        .user_agent(concat!("kas/", env!("CARGO_PKG_VERSION")))
}

/// Downloads provider artifacts over HTTPS with rustls.
pub struct HttpArtifactFetcher {
    client: reqwest::Client,
    allow_localhost_http: bool,
}

impl HttpArtifactFetcher {
    /// Builds a client that follows redirects and uses rustls (HTTPS only).
    ///
    /// # Errors
    /// Returns when the HTTP client cannot be constructed.
    pub fn new() -> Result<Self, RuntimeError> {
        let client = client_builder()
            .https_only(true)
            .build()
            .map_err(|source| RuntimeError::message(format!("http client: {source}")))?;
        Ok(Self {
            client,
            allow_localhost_http: false,
        })
    }

    /// Test client that may fetch `http://127.0.0.1` / `http://localhost` (never production hosts).
    ///
    /// # Errors
    /// Returns when the HTTP client cannot be constructed.
    #[cfg(any(test, feature = "testing"))]
    pub fn new_localhost_http() -> Result<Self, RuntimeError> {
        let client = client_builder()
            .build()
            .map_err(|source| RuntimeError::message(format!("http client: {source}")))?;
        Ok(Self {
            client,
            allow_localhost_http: true,
        })
    }

    fn ensure_url(&self, url: &str) -> AppResult<()> {
        if url.starts_with("https://") {
            return Ok(());
        }
        if self.allow_localhost_http
            && (url.starts_with("http://127.0.0.1:")
                || url.starts_with("http://127.0.0.1/")
                || url.starts_with("http://localhost:")
                || url.starts_with("http://localhost/"))
        {
            return Ok(());
        }
        Err(RuntimeError::message(format!("refusing non-HTTPS URL {url}")).into())
    }
}

#[async_trait::async_trait]
impl ArtifactFetcher for HttpArtifactFetcher {
    async fn get_text(&self, url: &str) -> AppResult<String> {
        self.ensure_url(url)?;
        let response = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|source| RuntimeError::message(format!("GET {url}: {source}")))?;
        if !response.status().is_success() {
            return Err(
                RuntimeError::message(format!("GET {url}: HTTP {}", response.status())).into(),
            );
        }
        response
            .text()
            .await
            .map_err(|source| RuntimeError::message(format!("read {url}: {source}")).into())
    }

    async fn fetch(
        &self,
        artifact: &Artifact,
        version_dir: &Path,
        progress: &(dyn Fn(InstallProgress) + Send + Sync),
        cancel: &CancelFlag,
    ) -> AppResult<()> {
        self.ensure_url(&artifact.url)?;
        if cancel.is_cancelled() {
            return Err(cancelled());
        }
        progress(InstallProgress {
            step: InstallStep::Download,
            done_bytes: 0,
            total_bytes: artifact.size,
        });
        let response = self
            .client
            .get(&artifact.url)
            .send()
            .await
            .map_err(|source| RuntimeError::message(format!("GET {}: {source}", artifact.url)))?;
        if !response.status().is_success() {
            return Err(RuntimeError::message(format!(
                "GET {}: HTTP {}",
                artifact.url,
                response.status()
            ))
            .into());
        }
        let total = response.content_length().or(artifact.size);
        if let (Some(expected), Some(actual)) = (artifact.size, response.content_length())
            && expected != actual
        {
            return Err(RuntimeError::message(format!(
                "size mismatch for {}: expected {expected}, got {actual}",
                artifact.url
            ))
            .into());
        }
        let temp_path = download_temp_path(version_dir, artifact);
        let done_bytes =
            match stream_to_temp(response, &temp_path, artifact, total, progress, cancel).await {
                Ok(bytes) => bytes,
                Err(err) => {
                    let _ = tokio::fs::remove_file(&temp_path).await;
                    return Err(err);
                }
            };
        progress(InstallProgress {
            step: InstallStep::Verify,
            done_bytes,
            total_bytes: total,
        });
        if cancel.is_cancelled() {
            let _ = tokio::fs::remove_file(&temp_path).await;
            return Err(cancelled());
        }
        progress(InstallProgress {
            step: InstallStep::Unpack,
            done_bytes,
            total_bytes: total,
        });
        let unpack_result = match artifact.unpack {
            Unpack::Executable => {
                place_verified_executable(&temp_path, &version_dir.join(&artifact.dest))
            }
            Unpack::TarGz => unpack_archive(&temp_path, ArchiveFormat::TarGz, version_dir),
            Unpack::Zip => unpack_archive(&temp_path, ArchiveFormat::Zip, version_dir),
            Unpack::TarGzFile => unpack_one_file(
                &temp_path,
                ArchiveFormat::TarGz,
                &artifact.dest,
                version_dir,
            ),
            Unpack::ZipFile => {
                unpack_one_file(&temp_path, ArchiveFormat::Zip, &artifact.dest, version_dir)
            }
        };
        let _ = tokio::fs::remove_file(&temp_path).await;
        unpack_result.map_err(Into::into)
    }
}

async fn stream_to_temp(
    response: reqwest::Response,
    temp_path: &Path,
    artifact: &Artifact,
    total: Option<u64>,
    progress: &(dyn Fn(InstallProgress) + Send + Sync),
    cancel: &CancelFlag,
) -> AppResult<u64> {
    if let Some(parent) = temp_path.parent() {
        tokio::fs::create_dir_all(parent).await.map_err(|source| {
            RuntimeError::message(format!("create {}: {source}", parent.display()))
        })?;
    }
    let mut file = tokio::fs::File::create(temp_path).await.map_err(|source| {
        RuntimeError::message(format!("create {}: {source}", temp_path.display()))
    })?;
    let mut stream = response.bytes_stream();
    let mut hasher = Sha256::new();
    let mut done_bytes = 0_u64;
    while let Some(chunk) = stream.next().await {
        if cancel.is_cancelled() {
            return Err(cancelled());
        }
        let chunk = chunk.map_err(|source| {
            RuntimeError::message(format!("download {}: {source}", artifact.url))
        })?;
        hasher.update(&chunk);
        file.write_all(&chunk).await.map_err(|source| {
            RuntimeError::message(format!("write {}: {source}", temp_path.display()))
        })?;
        done_bytes += chunk.len() as u64;
        progress(InstallProgress {
            step: InstallStep::Download,
            done_bytes,
            total_bytes: total,
        });
    }
    file.flush().await.map_err(|source| {
        RuntimeError::message(format!("flush {}: {source}", temp_path.display()))
    })?;
    drop(file);
    if let Some(expected) = artifact.size
        && expected != done_bytes
    {
        return Err(RuntimeError::message(format!(
            "size mismatch for {}: expected {expected}, got {done_bytes}",
            artifact.url
        ))
        .into());
    }
    verify_digest(&artifact.verify, hasher.finalize())?;
    Ok(done_bytes)
}

fn download_temp_path(version_dir: &Path, artifact: &Artifact) -> PathBuf {
    let label = artifact
        .dest
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("blob");
    version_dir.join(format!(".download-{label}"))
}

fn verify_digest(verify: &Verify, digest: impl AsRef<[u8]>) -> AppResult<()> {
    match verify {
        Verify::HttpsOnly => Ok(()),
        Verify::Sha256(expected) => {
            let actual = hex::encode(digest.as_ref());
            if actual.eq_ignore_ascii_case(expected) {
                Ok(())
            } else {
                Err(RuntimeError::message(format!(
                    "SHA-256 mismatch: expected {expected}, got {actual}"
                ))
                .into())
            }
        }
    }
}

fn cancelled() -> kas_app::AppError {
    kas_app::AppError::Validation("install cancelled".into())
}

/// Moves the downloaded executable into place; on macOS also verifies the `claude` code signature.
fn place_verified_executable(temp: &Path, dest: &Path) -> Result<(), RuntimeError> {
    place_executable(temp, dest)?;
    #[cfg(target_os = "macos")]
    verify_claude_codesign(dest)?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn verify_claude_codesign(path: &Path) -> Result<(), RuntimeError> {
    use std::process::Stdio;

    let name = path.file_name().and_then(|name| name.to_str());
    if name != Some("claude") {
        return Ok(());
    }
    let status = std::process::Command::new("codesign")
        .args(["--verify", "--verbose=2"])
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|source| RuntimeError::io(format!("codesign {}", path.display()), source))?;
    if !status.success() {
        return Err(RuntimeError::message(format!(
            "codesign --verify failed for {}",
            path.display()
        )));
    }
    Ok(())
}
