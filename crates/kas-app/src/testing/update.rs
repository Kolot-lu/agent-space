//! In-memory doubles for the self-update ports.

use crate::ports::{
    CannotInstall, DownloadProgress, InstallRefusal, ReleaseCandidate, ReleaseFeed, StagedUpdate,
    StoredUpdate, UpdateInstaller, UpdateRecord, UpdateSettingsStore, UpdateStateFile,
};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Ordered call log shared between the doubles, to assert step order.
pub type UpdateLog = Arc<Mutex<Vec<String>>>;

/// Release feed with a scripted answer.
#[derive(Default)]
pub struct FakeReleaseFeed {
    latest: Mutex<Option<ReleaseCandidate>>,
    fail_check: Mutex<Option<String>>,
    reject_signature: Mutex<bool>,
    fail_download: Mutex<bool>,
    downloads: Mutex<u32>,
}

impl FakeReleaseFeed {
    /// A feed offering nothing.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Offers `version` (archive size 1000) from now on; `None` offers nothing.
    pub fn offer(&self, version: Option<&str>) {
        *lock(&self.latest) = version.map(|version| ReleaseCandidate {
            version: version.to_owned(),
            name: format!("kas-{version}-test.tar.gz"),
            sha256: "00".repeat(32),
            size: 1000,
        });
    }

    /// Makes the next checks fail with a generic runtime message.
    pub fn fail_check(&self, fail: bool) {
        *lock(&self.fail_check) = fail.then_some("feed unreachable".to_owned());
    }

    /// Makes the next checks fail with this runtime message.
    pub fn fail_check_message(&self, message: impl Into<String>) {
        *lock(&self.fail_check) = Some(message.into());
    }

    /// Makes the next checks fail as an untrusted release (bad signature).
    pub fn reject_signature(&self, reject: bool) {
        *lock(&self.reject_signature) = reject;
    }

    /// Makes downloads fail.
    pub fn fail_download(&self, fail: bool) {
        *lock(&self.fail_download) = fail;
    }

    /// Downloads started so far.
    #[must_use]
    pub fn downloads(&self) -> u32 {
        *lock(&self.downloads)
    }
}

#[async_trait::async_trait]
impl ReleaseFeed for FakeReleaseFeed {
    async fn latest_after(&self, _current: &str) -> AppResult<Option<ReleaseCandidate>> {
        if *lock(&self.reject_signature) {
            return Err(AppError::Validation("signature does not match".to_owned()));
        }
        if let Some(message) = lock(&self.fail_check).clone() {
            return Err(AppError::Runtime(message));
        }
        Ok(lock(&self.latest).clone())
    }

    async fn download(
        &self,
        candidate: &ReleaseCandidate,
        progress: DownloadProgress,
    ) -> AppResult<StagedUpdate> {
        *lock(&self.downloads) += 1;
        progress(candidate.size / 2, candidate.size);
        if *lock(&self.fail_download) {
            return Err(AppError::Runtime("hash mismatch".to_owned()));
        }
        Ok(StagedUpdate {
            version: candidate.version.clone(),
            path: PathBuf::from("/exe/.kas.new"),
        })
    }
}

/// Installer that records calls in the shared [`UpdateLog`].
pub struct FakeInstaller {
    log: UpdateLog,
    blocked: Mutex<Option<InstallRefusal>>,
    fail_swap: Mutex<bool>,
    fail_restart: Mutex<bool>,
}

impl FakeInstaller {
    /// An installer that may install, logging into `log`.
    #[must_use]
    pub fn new(log: UpdateLog) -> Self {
        Self {
            log,
            blocked: Mutex::new(None),
            fail_swap: Mutex::new(false),
            fail_restart: Mutex::new(false),
        }
    }

    /// Makes [`UpdateInstaller::can_install`] fail with `reason` of kind
    /// [`CannotInstall::Other`] (`None` allows installs).
    pub fn block(&self, reason: Option<&str>) {
        *lock(&self.blocked) =
            reason.map(|reason| InstallRefusal::new(CannotInstall::Other, reason));
    }

    /// Makes [`UpdateInstaller::can_install`] fail with a refusal of `kind`.
    pub fn block_as(&self, kind: CannotInstall, reason: &str) {
        *lock(&self.blocked) = Some(InstallRefusal::new(kind, reason));
    }

    /// Makes the swap fail.
    pub fn fail_swap(&self, fail: bool) {
        *lock(&self.fail_swap) = fail;
    }

    /// Makes the restart fail.
    pub fn fail_restart(&self, fail: bool) {
        *lock(&self.fail_restart) = fail;
    }

    fn record(&self, entry: impl Into<String>) {
        lock(&self.log).push(entry.into());
    }
}

#[async_trait::async_trait]
impl UpdateInstaller for FakeInstaller {
    fn can_install(&self) -> Result<(), InstallRefusal> {
        lock(&self.blocked).clone().map_or(Ok(()), Err)
    }

    async fn swap(&self, staged: &StagedUpdate) -> AppResult<()> {
        self.record(format!("swap:{}", staged.version));
        if *lock(&self.fail_swap) {
            return Err(AppError::Runtime("read-only folder".to_owned()));
        }
        Ok(())
    }

    async fn rollback(&self) -> AppResult<()> {
        self.record("rollback");
        Ok(())
    }

    async fn cleanup(&self) -> AppResult<()> {
        self.record("cleanup");
        Ok(())
    }

    async fn restart(&self) -> AppResult<()> {
        self.record("restart");
        if *lock(&self.fail_restart) {
            return Err(AppError::Runtime("no service manager".to_owned()));
        }
        Ok(())
    }
}

/// In-memory `update-state.json`.
pub struct FakeStateFile {
    log: UpdateLog,
    record: Mutex<Option<UpdateRecord>>,
}

impl FakeStateFile {
    /// An empty state file logging saves into `log`.
    #[must_use]
    pub fn new(log: UpdateLog) -> Self {
        Self {
            log,
            record: Mutex::new(None),
        }
    }

    /// The stored record.
    #[must_use]
    pub fn current(&self) -> Option<UpdateRecord> {
        lock(&self.record).clone()
    }

    /// Replaces the stored record without logging.
    pub fn put(&self, record: Option<UpdateRecord>) {
        *lock(&self.record) = record;
    }
}

#[async_trait::async_trait]
impl UpdateStateFile for FakeStateFile {
    async fn load(&self) -> AppResult<Option<UpdateRecord>> {
        Ok(self.current())
    }

    async fn save(&self, record: &UpdateRecord) -> AppResult<()> {
        lock(&self.log).push(format!("state:{:?}", record.phase));
        self.put(Some(record.clone()));
        Ok(())
    }

    async fn clear(&self) -> AppResult<()> {
        lock(&self.log).push("state:cleared".to_owned());
        self.put(None);
        Ok(())
    }
}

/// In-memory settings row.
#[derive(Default)]
pub struct FakeUpdateSettings {
    stored: Mutex<StoredUpdate>,
}

impl FakeUpdateSettings {
    /// A store holding the defaults.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The stored row.
    #[must_use]
    pub fn current(&self) -> StoredUpdate {
        lock(&self.stored).clone()
    }
}

#[async_trait::async_trait]
impl UpdateSettingsStore for FakeUpdateSettings {
    async fn load(&self) -> AppResult<StoredUpdate> {
        Ok(self.current())
    }

    async fn save(&self, stored: &StoredUpdate) -> AppResult<()> {
        *lock(&self.stored) = stored.clone();
        Ok(())
    }
}
