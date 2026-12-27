//! In-memory storage marks and a recording scanner fake.

use crate::ports::{ScanSnapshot, ScannedNode, StorageMarks, StorageScanner};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::{AgentId, ProjectId, StorageMark};
use std::collections::HashMap;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;
use time::OffsetDateTime;
use tokio::sync::Notify;

/// In-memory [`StorageMarks`].
#[derive(Default)]
pub struct InMemoryStorageMarks {
    rows: Mutex<HashMap<(ProjectId, String), StorageMark>>,
}

impl InMemoryStorageMarks {
    /// Empty mark store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn clear_mark_field(
        &self,
        project: ProjectId,
        rel_path: &str,
        clear: impl FnOnce(&mut StorageMark),
    ) {
        if let Some(mark) = lock(&self.rows).get_mut(&(project, rel_path.to_owned())) {
            clear(mark);
        }
    }
}

#[async_trait::async_trait]
impl StorageMarks for InMemoryStorageMarks {
    async fn get_all(&self, project: ProjectId) -> AppResult<Vec<StorageMark>> {
        let mut marks: Vec<StorageMark> = lock(&self.rows)
            .iter()
            .filter(|((id, _), _)| *id == project)
            .map(|(_, mark)| mark.clone())
            .collect();
        marks.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
        Ok(marks)
    }

    async fn set_auto_since(
        &self,
        project: ProjectId,
        rel_path: &str,
        since: OffsetDateTime,
    ) -> AppResult<()> {
        let mut rows = lock(&self.rows);
        let entry = mark_entry(&mut rows, project, rel_path);
        if entry.auto_since.is_none() {
            entry.auto_since = Some(since);
        }
        Ok(())
    }

    async fn clear_auto_since(&self, project: ProjectId, rel_path: &str) -> AppResult<()> {
        self.clear_mark_field(project, rel_path, |mark| mark.auto_since = None);
        Ok(())
    }

    async fn request_approval(
        &self,
        project: ProjectId,
        rel_path: &str,
        agent: AgentId,
    ) -> AppResult<()> {
        let mut rows = lock(&self.rows);
        mark_entry(&mut rows, project, rel_path).approval_requested_by = Some(agent);
        Ok(())
    }

    async fn clear_approval(&self, project: ProjectId, rel_path: &str) -> AppResult<()> {
        self.clear_mark_field(project, rel_path, |mark| {
            mark.approval_requested_by = None;
        });
        Ok(())
    }

    async fn remove(&self, project: ProjectId, rel_path: &str) -> AppResult<()> {
        lock(&self.rows).remove(&(project, rel_path.to_owned()));
        Ok(())
    }
}

fn mark_entry<'a>(
    rows: &'a mut HashMap<(ProjectId, String), StorageMark>,
    project: ProjectId,
    rel_path: &str,
) -> &'a mut StorageMark {
    rows.entry((project, rel_path.to_owned()))
        .or_insert_with(|| StorageMark {
            rel_path: rel_path.to_owned(),
            auto_since: None,
            approval_requested_by: None,
        })
}

/// Scanner that returns a planted snapshot and records removals.
#[derive(Default)]
pub struct FakeStorageScanner {
    snapshot: Mutex<ScanSnapshot>,
    removed: Mutex<Vec<PathBuf>>,
    scans: AtomicUsize,
    fail_next: AtomicBool,
    volume: Mutex<(u64, u64)>,
    hold: AtomicBool,
    released: Notify,
    not_build_output: Mutex<Vec<PathBuf>>,
    moved: Mutex<Vec<PathBuf>>,
    hold_checks: AtomicBool,
    checks: AtomicUsize,
}

impl FakeStorageScanner {
    /// Empty scan result.
    #[must_use]
    pub fn new() -> Self {
        Self {
            snapshot: Mutex::new(ScanSnapshot {
                items: Vec::new(),
                volume_free_bytes: 0,
                volume_total_bytes: 0,
            }),
            removed: Mutex::new(Vec::new()),
            scans: AtomicUsize::new(0),
            fail_next: AtomicBool::new(false),
            volume: Mutex::new((0, 0)),
            hold: AtomicBool::new(false),
            released: Notify::new(),
            not_build_output: Mutex::new(Vec::new()),
            moved: Mutex::new(Vec::new()),
            hold_checks: AtomicBool::new(false),
            checks: AtomicUsize::new(0),
        }
    }

    /// Sets free and total bytes returned by [`StorageScanner::volume_space`].
    pub fn set_volume_space(&self, free: u64, total: u64) {
        *lock(&self.volume) = (free, total);
    }

    /// Makes [`StorageScanner::is_build_output`] refuse `dir`.
    pub fn refuse_build_output(&self, dir: PathBuf) {
        lock(&self.not_build_output).push(dir);
    }

    /// Makes [`StorageScanner::is_build_output`] wait until [`Self::release_build_checks`].
    pub fn hold_build_checks(&self) {
        self.hold_checks.store(true, Ordering::SeqCst);
    }

    /// Unblocks checks paused by [`Self::hold_build_checks`].
    pub fn release_build_checks(&self) {
        self.hold_checks.store(false, Ordering::SeqCst);
        self.released.notify_waiters();
    }

    /// How many times [`StorageScanner::is_build_output`] was called.
    #[must_use]
    pub fn build_checks(&self) -> usize {
        self.checks.load(Ordering::SeqCst)
    }

    /// Directories passed to [`StorageScanner::move_aside`], in order.
    #[must_use]
    pub fn moved(&self) -> Vec<PathBuf> {
        lock(&self.moved).clone()
    }

    /// Makes the next [`StorageScanner::scan`] fail.
    pub fn fail_next_scan(&self) {
        self.fail_next.store(true, Ordering::SeqCst);
    }

    /// How many times [`StorageScanner::scan`] was called.
    #[must_use]
    pub fn scan_count(&self) -> usize {
        self.scans.load(Ordering::SeqCst)
    }

    /// Makes [`StorageScanner::scan`] wait until [`Self::release_scans`].
    pub fn hold_scans(&self) {
        self.hold.store(true, Ordering::SeqCst);
    }

    /// Unblocks scans paused by [`Self::hold_scans`].
    pub fn release_scans(&self) {
        self.hold.store(false, Ordering::SeqCst);
        self.released.notify_waiters();
    }

    /// Replaces the snapshot returned by [`StorageScanner::scan`].
    pub fn set_snapshot(&self, snapshot: ScanSnapshot) {
        *lock(&self.snapshot) = snapshot;
    }

    /// Paths passed to [`StorageScanner::remove_under`].
    #[must_use]
    pub fn removed(&self) -> Vec<PathBuf> {
        lock(&self.removed).clone()
    }
}

#[async_trait::async_trait]
impl StorageScanner for FakeStorageScanner {
    async fn scan(
        &self,
        _zone: &Path,
        _legacy: Option<&Path>,
        _branches: &[crate::ports::RepoDefaultBranch],
    ) -> AppResult<ScanSnapshot> {
        self.scans.fetch_add(1, Ordering::SeqCst);
        wait_while(&self.hold, &self.released).await;
        if self.fail_next.swap(false, Ordering::SeqCst) {
            return Err(AppError::Runtime("scan failed".into()));
        }
        Ok(lock(&self.snapshot).clone())
    }

    async fn remove_under(&self, zone: &Path, target: &Path) -> AppResult<u64> {
        if !target.starts_with(zone) {
            return Err(AppError::Validation(format!(
                "refusing to remove path outside {}: {}",
                zone.display(),
                target.display()
            )));
        }
        let bytes = bytes_for(&lock(&self.snapshot).items, target);
        lock(&self.removed).push(target.to_path_buf());
        Ok(bytes)
    }

    async fn is_build_output(&self, _worktree: &Path, dir: &Path) -> bool {
        self.checks.fetch_add(1, Ordering::SeqCst);
        wait_while(&self.hold_checks, &self.released).await;
        !lock(&self.not_build_output).iter().any(|item| item == dir)
    }

    fn move_aside(&self, from: &Path, _to: &Path) -> AppResult<()> {
        lock(&self.moved).push(from.to_path_buf());
        Ok(())
    }

    async fn ensure_dir(&self, path: &Path) -> AppResult<()> {
        tokio::fs::create_dir_all(path)
            .await
            .map_err(|err| AppError::Runtime(err.to_string()))
    }

    fn different_volume(&self, _a: &Path, _b: &Path) -> bool {
        false
    }

    async fn volume_space(&self, _path: &Path) -> (u64, u64) {
        *lock(&self.volume)
    }
}

async fn wait_while(hold: &AtomicBool, released: &Notify) {
    loop {
        if !hold.load(Ordering::SeqCst) {
            return;
        }
        let notified = released.notified();
        if !hold.load(Ordering::SeqCst) {
            return;
        }
        notified.await;
    }
}

fn bytes_for(items: &[ScannedNode], target: &Path) -> u64 {
    for item in items {
        if item.abs_path == target {
            return item.bytes;
        }
        let nested = bytes_for(&item.children, target);
        if nested != 0 {
            return nested;
        }
    }
    0
}

/// Empty scanned node helper for tests.
#[must_use]
pub fn scanned(
    kind: kas_domain::StorageItemKind,
    rel_path: &str,
    abs_path: PathBuf,
    bytes: u64,
) -> ScannedNode {
    ScannedNode {
        kind,
        rel_path: rel_path.to_owned(),
        abs_path,
        bytes,
        modified_at: OffsetDateTime::UNIX_EPOCH,
        children: Vec::new(),
        dirty: false,
        unmerged: false,
    }
}
