//! Daemon self-update life cycle: check, download, drain, apply, and the startup decision.

mod apply;
mod check;
mod check_message;
mod startup;
mod types;

pub use startup::{MAX_ATTEMPTS, StartupAction, mark_rolled_back, on_startup, on_store_failure};
pub use types::{UpdateOutcome, UpdatePhase, UpdateProgress, UpdateResult, UpdateStatus};

use crate::ports::{
    Clock, ReleaseCandidate, ReleaseFeed, StagedUpdate, StoredUpdate, UpdateInstaller,
    UpdateSettings, UpdateSettingsStore, UpdateStateFile,
};
use crate::services::{AgentService, DataService, lock};
use crate::{AppError, AppResult};
use kas_domain::AgentId;
use std::cmp::Ordering;
use std::sync::{Arc, Mutex};
use time::OffsetDateTime;
use tokio::sync::broadcast;

/// Compares two version strings (`a.cmp(b)`); the real parser lives in the runtime crate.
pub type VersionCompare = fn(&str, &str) -> Ordering;

/// Seconds without a busy agent before `WhenIdle` applies.
pub const IDLE_BEFORE_APPLY_SECS: i64 = 120;
/// Seconds between automatic checks.
pub const CHECK_INTERVAL_SECS: i64 = 6 * 60 * 60;

/// The adapters an [`UpdateService`] drives.
#[derive(Clone)]
pub struct UpdatePorts {
    /// Release source.
    pub feed: Arc<dyn ReleaseFeed>,
    /// Executable swap and restart.
    pub installer: Arc<dyn UpdateInstaller>,
    /// `update-state.json`.
    pub state: Arc<dyn UpdateStateFile>,
    /// Settings row.
    pub settings: Arc<dyn UpdateSettingsStore>,
    /// Time source.
    pub clock: Arc<dyn Clock>,
}

pub(crate) struct Inner {
    phase: UpdatePhase,
    candidate: Option<ReleaseCandidate>,
    staged: Option<StagedUpdate>,
    progress: Option<UpdateProgress>,
    error: Option<String>,
    last_result: Option<UpdateResult>,
    stored: StoredUpdate,
    waiting_for: Vec<AgentId>,
    idle_since: Option<OffsetDateTime>,
    not_resumed: Vec<AgentId>,
    /// Automatic checks that failed in a row; reset by a check that reaches the feed.
    failed_checks: u32,
    /// No automatic check before this time (seconds) after a failed one.
    retry_at: Option<i64>,
}

/// Decides every step of the self-update; adapters do the I/O.
pub struct UpdateService {
    ports: UpdatePorts,
    agents: Arc<AgentService>,
    data: Arc<DataService>,
    current: String,
    compare: VersionCompare,
    inner: Mutex<Inner>,
    events: broadcast::Sender<UpdateStatus>,
}

impl UpdateService {
    /// Builds the service for the running `current` version. Call [`Self::start`] next.
    #[must_use]
    pub fn new(
        ports: UpdatePorts,
        agents: Arc<AgentService>,
        data: Arc<DataService>,
        current: impl Into<String>,
        compare: VersionCompare,
    ) -> Arc<Self> {
        Arc::new(Self {
            ports,
            agents,
            data,
            current: current.into(),
            compare,
            inner: Mutex::new(Inner {
                phase: UpdatePhase::Idle,
                candidate: None,
                staged: None,
                progress: None,
                error: None,
                last_result: None,
                stored: StoredUpdate::default(),
                waiting_for: Vec::new(),
                idle_since: None,
                not_resumed: Vec::new(),
                failed_checks: 0,
                retry_at: None,
            }),
            events: broadcast::channel(16).0,
        })
    }

    /// Loads the stored settings. Call once at daemon start, after the store is open.
    ///
    /// # Errors
    /// Storage failures from the settings store.
    pub async fn start(&self) -> AppResult<()> {
        let stored = self.ports.settings.load().await?;
        lock(&self.inner).stored = stored;
        Ok(())
    }

    /// Status changes, one message per change.
    #[must_use]
    pub fn subscribe(&self) -> broadcast::Receiver<UpdateStatus> {
        self.events.subscribe()
    }

    /// The current status.
    #[must_use]
    pub fn status(&self) -> UpdateStatus {
        self.snapshot(&lock(&self.inner))
    }

    /// The current settings.
    #[must_use]
    pub fn settings(&self) -> UpdateSettings {
        lock(&self.inner).stored.settings
    }

    /// Persists new settings and publishes the change.
    ///
    /// # Errors
    /// Storage failures; the previous settings stay in effect.
    pub async fn set_settings(&self, settings: UpdateSettings) -> AppResult<UpdateSettings> {
        let mut stored = lock(&self.inner).stored.clone();
        stored.settings = settings;
        self.ports.settings.save(&stored).await?;
        lock(&self.inner).stored = stored;
        self.publish();
        Ok(settings)
    }

    fn snapshot(&self, inner: &Inner) -> UpdateStatus {
        let refusal = self.ports.installer.can_install().err();
        UpdateStatus {
            current: self.current.clone(),
            phase: inner.phase,
            available: inner.candidate.as_ref().map(|c| c.version.clone()),
            progress: inner.progress,
            can_install: refusal.is_none(),
            cannot_install: refusal.as_ref().map(|refusal| refusal.kind),
            cannot_install_reason: refusal.map(|refusal| refusal.reason),
            waiting_for: inner.waiting_for.clone(),
            last_check_at: inner.stored.last_check_at,
            last_result: inner.last_result.clone(),
            settings: inner.stored.settings,
            error: inner.error.clone(),
        }
    }

    pub(crate) fn publish(&self) {
        let _ = self.events.send(self.status());
    }

    /// Mutates the state under the lock, then publishes the new status.
    pub(crate) fn update(&self, change: impl FnOnce(&mut Inner)) {
        change(&mut lock(&self.inner));
        self.publish();
    }

    /// Persists `check`-related fields of the stored row.
    pub(crate) async fn save_stored(
        &self,
        change: impl FnOnce(&mut StoredUpdate),
    ) -> AppResult<()> {
        let mut stored = lock(&self.inner).stored.clone();
        change(&mut stored);
        self.ports.settings.save(&stored).await?;
        lock(&self.inner).stored = stored;
        Ok(())
    }

    pub(crate) fn now_secs(&self) -> i64 {
        self.ports.clock.now().unix_timestamp()
    }

    pub(crate) fn newer_than_current(&self, version: &str) -> bool {
        (self.compare)(version, &self.current) == Ordering::Greater
    }

    pub(crate) fn invalid(message: &str) -> AppError {
        AppError::Validation(message.to_owned())
    }
}
