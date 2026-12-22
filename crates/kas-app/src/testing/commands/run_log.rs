//! In-memory [`crate::ports::RunLogStore`] for tests.

use crate::AppResult;
use crate::ports::{
    RunLogLine, RunLogSize, RunLogStore, RunLogWriter, TRUNCATED_MIDDLE_MARKER,
    search_numbered_lines,
};
use kas_domain::{CommandId, CommandRun, ProjectId};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use time::{Duration, OffsetDateTime};

/// Scriptable in-memory run log with optional size caps for truncation tests.
pub struct FakeRunLogStore {
    state: Arc<State>,
}

struct State {
    max_bytes: u64,
    tail_bytes: u64,
    opens: AtomicUsize,
    entries: Mutex<HashMap<(ProjectId, CommandId), Entry>>,
}

#[derive(Debug)]
struct Entry {
    lines: Vec<String>,
    bytes: u64,
    total_lines: u64,
    truncated_middle: bool,
    dropped_lines: u64,
    modified_at: OffsetDateTime,
}

impl Default for Entry {
    fn default() -> Self {
        Self {
            lines: Vec::new(),
            bytes: 0,
            total_lines: 0,
            truncated_middle: false,
            dropped_lines: 0,
            modified_at: OffsetDateTime::UNIX_EPOCH,
        }
    }
}

impl FakeRunLogStore {
    /// Unlimited in-memory store.
    #[must_use]
    pub fn new() -> Self {
        Self::with_caps(u64::MAX, u64::MAX)
    }

    /// Store that rolls after `max_bytes` (approx by char length).
    #[must_use]
    pub fn with_caps(max_bytes: u64, tail_bytes: u64) -> Self {
        Self {
            state: Arc::new(State {
                max_bytes: max_bytes.max(1),
                tail_bytes: tail_bytes.max(1).min(max_bytes),
                opens: AtomicUsize::new(0),
                entries: Mutex::new(HashMap::new()),
            }),
        }
    }

    /// How many times [`RunLogStore::open`] was called.
    #[must_use]
    pub fn open_count(&self) -> usize {
        self.state.opens.load(Ordering::SeqCst)
    }

    fn key(run: &CommandRun) -> (ProjectId, CommandId) {
        (run.project(), run.id())
    }

    fn with_entry<T>(&self, run: &CommandRun, f: impl FnOnce(&Entry) -> T) -> Option<T> {
        let map = self
            .state
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.get(&Self::key(run)).map(f)
    }

    fn marker(entry: &Entry) -> RunLogLine {
        RunLogLine {
            number: 0,
            text: format!(
                "{TRUNCATED_MIDDLE_MARKER} dropped {} lines",
                entry.dropped_lines
            ),
        }
    }
}

impl Default for FakeRunLogStore {
    fn default() -> Self {
        Self::new()
    }
}

impl State {
    fn append_line(&self, key: (ProjectId, CommandId), line: String) {
        let mut map = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let entry = map.entry(key).or_default();
        let add = line.len() as u64 + 1;
        entry.lines.push(line);
        entry.bytes = entry.bytes.saturating_add(add);
        entry.total_lines = entry.total_lines.saturating_add(1);
        entry.modified_at = OffsetDateTime::now_utc();
        if entry.bytes <= self.max_bytes {
            return;
        }
        let mut kept = Vec::new();
        let mut kept_bytes = 0_u64;
        for text in entry.lines.iter().rev() {
            let add = text.len() as u64 + 1;
            if kept_bytes + add > self.tail_bytes && !kept.is_empty() {
                break;
            }
            kept.push(text.clone());
            kept_bytes += add;
        }
        kept.reverse();
        entry.dropped_lines = entry.total_lines.saturating_sub(kept.len() as u64);
        entry.truncated_middle = true;
        entry.lines = kept;
        entry.bytes = kept_bytes;
    }
}

struct FakeWriter {
    state: Arc<State>,
    key: (ProjectId, CommandId),
}

impl RunLogWriter for FakeWriter {
    fn write_line(&mut self, line: String) -> AppResult<()> {
        self.state.append_line(self.key, line);
        Ok(())
    }

    fn finish(self: Box<Self>) -> AppResult<()> {
        Ok(())
    }
}

impl RunLogStore for FakeRunLogStore {
    fn open(&self, run: &CommandRun) -> AppResult<Box<dyn RunLogWriter>> {
        self.state.opens.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(FakeWriter {
            state: Arc::clone(&self.state),
            key: Self::key(run),
        }))
    }

    fn read(&self, run: &CommandRun, from: u64, count: usize) -> AppResult<Vec<RunLogLine>> {
        Ok(self
            .with_entry(run, |entry| {
                let from = from.max(1);
                let mut out = Vec::new();
                if entry.truncated_middle && from <= entry.dropped_lines.max(1) {
                    out.push(Self::marker(entry));
                }
                let start = from.max(entry.dropped_lines.saturating_add(1));
                let mut taken = 0_usize;
                for (index, text) in entry.lines.iter().enumerate() {
                    let number = entry.dropped_lines + index as u64 + 1;
                    if number < start {
                        continue;
                    }
                    out.push(RunLogLine {
                        number,
                        text: text.clone(),
                    });
                    taken += 1;
                    if taken >= count {
                        break;
                    }
                }
                out
            })
            .unwrap_or_default())
    }

    fn search(
        &self,
        run: &CommandRun,
        query: &str,
        max_hits: usize,
        _context: usize,
    ) -> AppResult<Vec<RunLogLine>> {
        Ok(self
            .with_entry(run, |entry| {
                let mut hits =
                    search_numbered_lines(entry.lines.iter().map(String::as_str), query, max_hits);
                for hit in &mut hits {
                    hit.number = hit.number.saturating_add(entry.dropped_lines);
                }
                if entry.truncated_middle {
                    hits.insert(0, Self::marker(entry));
                }
                hits
            })
            .unwrap_or_default())
    }

    fn size(&self, run: &CommandRun) -> AppResult<RunLogSize> {
        Ok(self
            .with_entry(run, |entry| RunLogSize {
                lines: entry.total_lines,
                bytes: entry.bytes,
                truncated_middle: entry.truncated_middle,
                dropped_lines: entry.dropped_lines,
            })
            .unwrap_or_default())
    }

    fn remove(&self, run: &CommandRun) -> AppResult<()> {
        self.state
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&Self::key(run));
        Ok(())
    }

    fn prune(&self, now: OffsetDateTime) -> AppResult<u32> {
        let mut map = self
            .state
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let max_age = Duration::days(crate::ports::RUN_LOG_MAX_AGE_DAYS);
        let before = map.len();
        map.retain(|_, entry| now - entry.modified_at < max_age);
        let mut by_project: HashMap<ProjectId, Vec<(CommandId, OffsetDateTime)>> = HashMap::new();
        for ((project, id), entry) in map.iter() {
            by_project
                .entry(*project)
                .or_default()
                .push((*id, entry.modified_at));
        }
        for (project, mut list) in by_project {
            list.sort_by_key(|(_, at)| *at);
            let drop_n = list
                .len()
                .saturating_sub(crate::ports::RUN_LOG_MAX_PER_PROJECT);
            for (id, _) in list.into_iter().take(drop_n) {
                map.remove(&(project, id));
            }
        }
        Ok(u32::try_from(before.saturating_sub(map.len())).unwrap_or(u32::MAX))
    }

    fn list_project(
        &self,
        project: ProjectId,
    ) -> AppResult<Vec<(String, PathBuf, u64, OffsetDateTime)>> {
        let map = self
            .state
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(map
            .iter()
            .filter(|((p, _), _)| *p == project)
            .map(|((_, id), entry)| {
                let name = format!("{id}.log");
                (
                    format!("command-logs/{name}"),
                    PathBuf::from(&name),
                    entry.bytes,
                    entry.modified_at,
                )
            })
            .collect())
    }

    fn exists(&self, project: ProjectId, id: CommandId) -> bool {
        self.state
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains_key(&(project, id))
    }
}
