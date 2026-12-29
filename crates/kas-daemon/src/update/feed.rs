//! Release source: signed checksum list and archive from GitHub Releases (or a test server).

use kas_app::{AppError, AppResult, DownloadProgress, ReleaseCandidate, ReleaseFeed, StagedUpdate};
use kas_runtime::update::{
    MAX_ARCHIVE_BYTES, MAX_SUMS_BYTES, Os, Version, pick_archive, smoke_test, stage_archive,
    staged_path, verify_signature,
};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::AsyncWriteExt;

/// Seconds a request may take before it fails.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// Progress is reported at most once per this many bytes.
const PROGRESS_STEP: u64 = 512 * 1024;

/// Downloads release files over HTTP and stages the new binary next to the executable.
pub struct HttpReleaseFeed {
    client: reqwest::Client,
    base: String,
    keys: Vec<[u8; 32]>,
    triple: String,
    exe: PathBuf,
    data_dir: PathBuf,
}

impl HttpReleaseFeed {
    /// A feed for `base` (`https://github.com/<owner>/<repo>`), staging beside `exe`.
    ///
    /// # Errors
    /// The HTTP client could not be built.
    pub fn new(
        base: &str,
        keys: Vec<[u8; 32]>,
        triple: &str,
        exe: PathBuf,
        data_dir: PathBuf,
    ) -> AppResult<Self> {
        let client = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .user_agent(concat!("kas/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|err| AppError::Runtime(format!("build the update client: {err}")))?;
        Ok(Self {
            client,
            base: base.trim_end_matches('/').to_owned(),
            keys,
            triple: triple.to_owned(),
            exe,
            data_dir,
        })
    }

    fn os(&self) -> Os {
        Os::from_triple(&self.triple)
    }

    fn updates_dir(&self, version: &str) -> PathBuf {
        self.data_dir.join("updates").join(version)
    }

    async fn get_small(&self, name: &str) -> AppResult<Option<Vec<u8>>> {
        let url = format!("{}/releases/latest/download/{name}", self.base);
        let Some(mut response) = self.get_optional(&url).await? else {
            return Ok(None);
        };
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|err| net_err("read", err))? {
            if body.len() + chunk.len() > MAX_SUMS_BYTES {
                return Err(AppError::Validation(format!("{name} is too large")));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(Some(body))
    }

    async fn get_optional(&self, url: &str) -> AppResult<Option<reqwest::Response>> {
        let response = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|err| net_err("fetch", err))?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        response
            .error_for_status()
            .map(Some)
            .map_err(|err| net_err("fetch", err))
    }

    async fn get(&self, url: &str) -> AppResult<reqwest::Response> {
        self.get_optional(url)
            .await?
            .ok_or_else(|| AppError::Runtime("the release file is missing".into()))
    }

    async fn fetch_archive(
        &self,
        candidate: &ReleaseCandidate,
        archive: &Path,
        progress: &DownloadProgress,
    ) -> AppResult<()> {
        let url = format!(
            "{}/releases/download/v{}/{}",
            self.base, candidate.version, candidate.name
        );
        let mut response = self.get(&url).await?;
        let total = response.content_length().unwrap_or(0);
        if total > MAX_ARCHIVE_BYTES {
            return Err(AppError::Runtime("the update archive is too large".into()));
        }
        let mut file = tokio::fs::File::create(archive)
            .await
            .map_err(io("create"))?;
        let (mut done, mut reported) = (0_u64, 0_u64);
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|err| net_err("download", err))?
        {
            done += chunk.len() as u64;
            if done > MAX_ARCHIVE_BYTES {
                return Err(AppError::Runtime("the update archive is too large".into()));
            }
            file.write_all(&chunk).await.map_err(io("write"))?;
            if done - reported >= PROGRESS_STEP {
                reported = done;
                progress(done, total.max(done));
            }
        }
        file.sync_all().await.map_err(io("sync"))?;
        progress(done, done);
        Ok(())
    }

    async fn stage(
        &self,
        candidate: &ReleaseCandidate,
        archive: PathBuf,
    ) -> AppResult<StagedUpdate> {
        let (sha, triple, exe) = (
            candidate.sha256.clone(),
            self.triple.clone(),
            self.exe.clone(),
        );
        let path =
            tokio::task::spawn_blocking(move || stage_archive(&archive, &sha, &triple, &exe))
                .await
                .map_err(|err| AppError::Runtime(format!("unpack task: {err}")))?
                .map_err(|err| AppError::Runtime(err.to_string()))?;
        let version = Version::parse(&candidate.version).map_err(|err| runtime(&err))?;
        smoke_test(&path, &version)
            .await
            .map_err(|err| runtime(&err))?;
        Ok(StagedUpdate {
            version: candidate.version.clone(),
            path,
        })
    }

    async fn discard(&self, version: &str) {
        let _ = tokio::fs::remove_dir_all(self.updates_dir(version)).await;
        let _ = tokio::fs::remove_file(staged_path(&self.exe, self.os())).await;
    }
}

fn runtime(err: &kas_runtime::RuntimeError) -> AppError {
    AppError::Runtime(err.to_string())
}

fn net_err(action: &'static str, err: reqwest::Error) -> AppError {
    let reason = if err.is_connect() || err.is_timeout() {
        "no internet connection".to_owned()
    } else if let Some(status) = err.status() {
        format!("HTTP {}", status.as_u16())
    } else {
        err.without_url().to_string()
    };
    AppError::Runtime(format!("{action} the release files: {reason}"))
}

fn io(action: &'static str) -> impl FnOnce(std::io::Error) -> AppError {
    move |err| AppError::Runtime(format!("{action} the update archive: {err}"))
}

#[async_trait::async_trait]
impl ReleaseFeed for HttpReleaseFeed {
    async fn latest_after(&self, current: &str) -> AppResult<Option<ReleaseCandidate>> {
        let Some(sums) = self.get_small("SHA256SUMS").await? else {
            return Ok(None);
        };
        let Some(signature) = self.get_small("SHA256SUMS.sig").await? else {
            return Err(AppError::Validation(
                "the release signature file is missing".into(),
            ));
        };
        verify_signature(&sums, &signature, &self.keys)
            .map_err(|err| AppError::Validation(err.to_string()))?;
        let text = String::from_utf8(sums)
            .map_err(|_| AppError::Validation("SHA256SUMS is not text".into()))?;
        let Some(file) = pick_archive(&text, &self.triple) else {
            return Ok(None);
        };
        let newer = Version::parse(current).is_ok_and(|current| file.version > current);
        Ok(newer.then(|| ReleaseCandidate {
            version: file.version.to_string(),
            name: file.name,
            sha256: file.sha256,
            size: 0,
        }))
    }

    async fn download(
        &self,
        candidate: &ReleaseCandidate,
        progress: DownloadProgress,
    ) -> AppResult<StagedUpdate> {
        if Path::new(&candidate.name)
            .file_name()
            .and_then(|n| n.to_str())
            != Some(candidate.name.as_str())
        {
            return Err(AppError::Runtime(
                "the archive name is not a file name".into(),
            ));
        }
        let dir = self.updates_dir(&candidate.version);
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(io("create the folder of"))?;
        let archive = dir.join(&candidate.name);
        let result = match self.fetch_archive(candidate, &archive, &progress).await {
            Ok(()) => self.stage(candidate, archive).await,
            Err(err) => Err(err),
        };
        if result.is_err() {
            self.discard(&candidate.version).await;
        }
        result
    }
}
