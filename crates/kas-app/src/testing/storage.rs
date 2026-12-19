//! In-memory storage marks and a recording scanner fake.

use crate::ports::{ScanSnapshot, ScannedNode, StorageMarks, StorageScanner};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::{AgentId, ProjectId, StorageMark};
use std::collections::HashMap;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;
use time::OffsetDateTime;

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
        if let Some(mark) = lock(&self.rows).get_mut(&(project, rel_path.to_owned())) {
            mark.auto_since = None;
        }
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
    fail_next: std::sync::atomic::AtomicBool,
    volume: Mutex<(u64, u64)>,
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
            fail_next: std::sync::atomic::AtomicBool::new(false),
            volume: Mutex::new((0, 0)),
        }
    }

    /// Sets free and total bytes returned by [`StorageScanner::volume_space`].
    pub fn set_volume_space(&self, free: u64, total: u64) {
        *lock(&self.volume) = (free, total);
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
        _default_branch: Option<&str>,
    ) -> AppResult<ScanSnapshot> {
        self.scans.fetch_add(1, Ordering::SeqCst);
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
        lock(&self.removed).push(target.to_path_buf());
        Ok(0)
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
