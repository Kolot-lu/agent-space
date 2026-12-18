//! In-memory [`BackupStore`] for `DataService` tests.

use crate::ports::{BackupInfo, BackupReason, BackupStore};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// In-memory backup adapter with optional failure injection.
#[derive(Default)]
pub struct FakeBackupStore {
    state: Mutex<FakeBackupState>,
    data_dir: PathBuf,
    db_path: PathBuf,
    next_stamp: AtomicI64,
    fail_create: Mutex<bool>,
}

#[derive(Default)]
struct FakeBackupState {
    items: HashMap<String, BackupInfo>,
    staged: Option<String>,
}

impl FakeBackupStore {
    /// Empty store rooted at `data_dir` (db at `data_dir/kas.db`).
    #[must_use]
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        let data_dir = data_dir.into();
        let db_path = data_dir.join("kas.db");
        Self {
            state: Mutex::new(FakeBackupState::default()),
            data_dir,
            db_path,
            next_stamp: AtomicI64::new(unix_now()),
            fail_create: Mutex::new(false),
        }
    }

    /// When true, the next [`BackupStore::create`] fails.
    pub fn set_fail_create(&self, fail: bool) {
        *lock(&self.fail_create) = fail;
    }

    /// Inserts a backup entry without going through create.
    pub fn insert(&self, info: BackupInfo) {
        lock(&self.state).items.insert(info.name.clone(), info);
    }

    /// Name staged for restore, if any.
    #[must_use]
    pub fn staged_name(&self) -> Option<String> {
        lock(&self.state).staged.clone()
    }
}

#[async_trait::async_trait]
impl BackupStore for FakeBackupStore {
    async fn create(&self, reason: BackupReason) -> AppResult<BackupInfo> {
        if *lock(&self.fail_create) {
            return Err(AppError::Storage("forced backup failure".into()));
        }
        let created_at = self.next_stamp.fetch_add(1, Ordering::SeqCst);
        let schema_version = 9;
        let seq = created_at.rem_euclid(1_000_000);
        let name = format!(
            "kas-20200101-{seq:06}-{}-v{schema_version}.db",
            reason.as_str()
        );
        let info = BackupInfo {
            name: name.clone(),
            reason,
            created_at,
            size_bytes: 128,
            schema_version,
            compatible: true,
        };
        lock(&self.state).items.insert(name, info.clone());
        Ok(info)
    }

    async fn list(&self) -> AppResult<Vec<BackupInfo>> {
        let mut items: Vec<BackupInfo> = lock(&self.state).items.values().cloned().collect();
        items.sort_by_key(|item| std::cmp::Reverse(item.created_at));
        Ok(items)
    }

    async fn delete(&self, name: &str) -> AppResult<()> {
        let mut state = lock(&self.state);
        if state.items.remove(name).is_none() {
            return Err(AppError::NotFound {
                entity: "backup",
                id: name.to_owned(),
            });
        }
        Ok(())
    }

    async fn stage_restore(&self, name: &str) -> AppResult<()> {
        let state = lock(&self.state);
        if !state.items.contains_key(name) {
            return Err(AppError::NotFound {
                entity: "backup",
                id: name.to_owned(),
            });
        }
        drop(state);
        lock(&self.state).staged = Some(name.to_owned());
        Ok(())
    }

    fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    fn db_path(&self) -> &Path {
        &self.db_path
    }
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}
