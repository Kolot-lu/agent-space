//! On-disk command run output log.

use crate::AppResult;
use kas_domain::{CommandId, CommandRun, ProjectId};
use time::OffsetDateTime;

/// Default hard cap on one run log (32 MiB).
pub const RUN_LOG_MAX_BYTES: u64 = 32 * 1024 * 1024;

/// Bytes kept after the middle is truncated (4 MiB rolling tail).
pub const RUN_LOG_TAIL_BYTES: u64 = 4 * 1024 * 1024;

/// Retention: finished logs older than this are pruned.
pub const RUN_LOG_MAX_AGE_DAYS: i64 = 7;

/// Retention: keep at most this many newest logs per project.
pub const RUN_LOG_MAX_PER_PROJECT: usize = 200;

/// Marker prefix embedded when the middle of a log was dropped.
pub const TRUNCATED_MIDDLE_MARKER: &str = "truncated_middle:";

/// Flush the buffered writer at least this often while a run is live.
pub const RUN_LOG_FLUSH_INTERVAL: std::time::Duration = std::time::Duration::from_secs(1);

/// Flush after this many buffered bytes (in addition to the time interval).
pub const RUN_LOG_FLUSH_BYTES: u64 = 64 * 1024;

/// Size and truncation facts for one run log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RunLogSize {
    /// Number of content lines (excluding the truncation marker when present).
    pub lines: u64,
    /// On-disk byte size.
    pub bytes: u64,
    /// True when the middle was dropped past [`RUN_LOG_MAX_BYTES`].
    pub truncated_middle: bool,
    /// Lines discarded when the middle was truncated.
    pub dropped_lines: u64,
}

/// One numbered log line (1-based), possibly a truncation marker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunLogLine {
    /// 1-based line number in the logical log (marker uses `0`).
    pub number: u64,
    /// Line text without trailing newline.
    pub text: String,
}

/// Case-insensitive substring search over an ordered line sequence (1-based numbers).
#[must_use]
pub fn search_numbered_lines<I, S>(lines: I, query: &str, max_hits: usize) -> Vec<RunLogLine>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let needle = query.to_ascii_lowercase();
    lines
        .into_iter()
        .enumerate()
        .filter(|(_, text)| text.as_ref().to_ascii_lowercase().contains(&needle))
        .take(max_hits)
        .map(|(index, text)| RunLogLine {
            number: index as u64 + 1,
            text: text.as_ref().to_owned(),
        })
        .collect()
}

/// Per-run writer: one open file, buffered writes, no per-line open/close.
pub trait RunLogWriter: Send {
    /// Queues one already-masked line (does not block on disk I/O).
    ///
    /// # Errors
    /// Channel closed or writer-task failure.
    fn write_line(&mut self, line: String) -> AppResult<()>;

    /// Flushes buffers, closes the file and waits for the writer task.
    ///
    /// # Errors
    /// I/O or writer-task failures.
    fn finish(self: Box<Self>) -> AppResult<()>;
}

/// Persists masked stdout/stderr lines for a command run.
pub trait RunLogStore: Send + Sync {
    /// Opens a writer for `run` (one file handle for the whole run).
    ///
    /// # Errors
    /// I/O failures while creating the log file.
    fn open(&self, run: &CommandRun) -> AppResult<Box<dyn RunLogWriter>>;

    /// Reads up to `count` lines starting at 1-based `from` (inclusive), streaming.
    ///
    /// # Errors
    /// I/O failures while reading.
    fn read(&self, run: &CommandRun, from: u64, count: usize) -> AppResult<Vec<RunLogLine>>;

    /// Case-insensitive substring search with optional surrounding context lines.
    ///
    /// # Errors
    /// I/O failures while reading.
    fn search(
        &self,
        run: &CommandRun,
        query: &str,
        max_hits: usize,
        context: usize,
    ) -> AppResult<Vec<RunLogLine>>;

    /// Returns size / truncation facts for `run` (zeros when the log is missing).
    ///
    /// # Errors
    /// I/O failures while stating the file.
    fn size(&self, run: &CommandRun) -> AppResult<RunLogSize>;

    /// Deletes the log for `run` when present.
    ///
    /// # Errors
    /// I/O failures while removing.
    fn remove(&self, run: &CommandRun) -> AppResult<()>;

    /// Deletes finished logs older than [`RUN_LOG_MAX_AGE_DAYS`] and beyond the newest
    /// [`RUN_LOG_MAX_PER_PROJECT`] per project. Uses file mtime as age. Does not take a
    /// write lock shared with live writers (only finished runs are pruned).
    ///
    /// # Errors
    /// I/O failures while scanning or removing.
    fn prune(&self, now: OffsetDateTime) -> AppResult<u32>;

    /// Lists log files for `project` as `(rel_name, abs_path, bytes, modified_at)`.
    ///
    /// # Errors
    /// I/O failures while scanning.
    fn list_project(
        &self,
        project: ProjectId,
    ) -> AppResult<Vec<(String, std::path::PathBuf, u64, OffsetDateTime)>>;

    /// Returns whether a log exists for `(project, id)`.
    fn exists(&self, project: ProjectId, id: CommandId) -> bool;
}
