//! File-backed [`kas_app::RunLogStore`] under `<data dir>/commands/<project>/<run id>.log`.

use crate::run_log_io::{
    list_project_logs, log_path, log_size, meta_path, project_dir, read_range, search_stream,
};
use crate::run_log_prune::prune_project_dir;
use crate::run_log_writer::ChannelRunLogWriter;
use kas_app::{
    AppError, AppResult, RUN_LOG_MAX_AGE_DAYS, RUN_LOG_MAX_BYTES, RUN_LOG_TAIL_BYTES, RunLogLine,
    RunLogSize, RunLogStore, RunLogWriter,
};
use kas_domain::{CommandId, CommandRun, ProjectId};
use std::fs;
use std::path::PathBuf;
use time::{Duration, OffsetDateTime};

/// On-disk run log store rooted at `<data_dir>/commands`.
///
/// Live writers use a per-run OS thread + channel (no global mutex). `prune` only
/// deletes finished logs and does not lock against writers.
pub struct FileRunLogStore {
    root: PathBuf,
    max_bytes: u64,
    tail_bytes: u64,
}

impl FileRunLogStore {
    /// Creates a store under `data_dir/commands` with production caps.
    #[must_use]
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self::with_caps(data_dir, RUN_LOG_MAX_BYTES, RUN_LOG_TAIL_BYTES)
    }

    /// Creates a store with custom size caps (tests use small values).
    #[must_use]
    pub fn with_caps(data_dir: impl Into<PathBuf>, max_bytes: u64, tail_bytes: u64) -> Self {
        Self {
            root: data_dir.into().join("commands"),
            max_bytes: max_bytes.max(1),
            tail_bytes: tail_bytes.max(1).min(max_bytes),
        }
    }
}

impl RunLogStore for FileRunLogStore {
    fn open(&self, run: &CommandRun) -> AppResult<Box<dyn RunLogWriter>> {
        Ok(Box::new(ChannelRunLogWriter::spawn(
            &self.root,
            run.project(),
            run.id(),
            self.max_bytes,
            self.tail_bytes,
        )?))
    }

    fn read(&self, run: &CommandRun, from: u64, count: usize) -> AppResult<Vec<RunLogLine>> {
        read_range(
            &log_path(&self.root, run.project(), run.id()),
            &meta_path(&self.root, run.project(), run.id()),
            from,
            count,
        )
    }

    fn search(
        &self,
        run: &CommandRun,
        query: &str,
        max_hits: usize,
        context: usize,
    ) -> AppResult<Vec<RunLogLine>> {
        search_stream(
            &log_path(&self.root, run.project(), run.id()),
            &meta_path(&self.root, run.project(), run.id()),
            query,
            max_hits,
            context,
        )
    }

    fn size(&self, run: &CommandRun) -> AppResult<RunLogSize> {
        log_size(
            &log_path(&self.root, run.project(), run.id()),
            &meta_path(&self.root, run.project(), run.id()),
        )
    }

    fn remove(&self, run: &CommandRun) -> AppResult<()> {
        for path in [
            log_path(&self.root, run.project(), run.id()),
            meta_path(&self.root, run.project(), run.id()),
        ] {
            if path.exists() {
                fs::remove_file(&path).map_err(|source| {
                    AppError::Runtime(format!("remove {}: {source}", path.display()))
                })?;
            }
        }
        Ok(())
    }

    fn prune(&self, now: OffsetDateTime) -> AppResult<u32> {
        if !self.root.exists() {
            return Ok(0);
        }
        let mut removed = 0_u32;
        let max_age = Duration::days(RUN_LOG_MAX_AGE_DAYS);
        let projects = fs::read_dir(&self.root).map_err(|source| {
            AppError::Runtime(format!("read {}: {source}", self.root.display()))
        })?;
        for entry in projects {
            let entry = entry.map_err(|source| {
                AppError::Runtime(format!("read {}: {source}", self.root.display()))
            })?;
            if !entry.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            removed += prune_project_dir(&entry.path(), now, max_age)?;
        }
        Ok(removed)
    }

    fn list_project(
        &self,
        project: ProjectId,
    ) -> AppResult<Vec<(String, PathBuf, u64, OffsetDateTime)>> {
        list_project_logs(&project_dir(&self.root, project))
    }

    fn exists(&self, project: ProjectId, id: CommandId) -> bool {
        log_path(&self.root, project, id).exists()
    }
}

#[cfg(test)]
#[path = "run_log_tests.rs"]
mod tests;
