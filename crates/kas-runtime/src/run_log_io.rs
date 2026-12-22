//! Streaming read helpers for [`super::run_log::FileRunLogStore`].

use kas_app::{AppError, AppResult, RunLogLine, RunLogSize, TRUNCATED_MIDDLE_MARKER};
use kas_domain::{CommandId, ProjectId};
use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

/// Meta facts persisted beside the log file.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct LogMeta {
    pub truncated: bool,
    pub dropped: u64,
    pub lines: u64,
}

pub(super) fn read_meta(path: &Path) -> LogMeta {
    let Ok(text) = fs::read_to_string(path) else {
        return LogMeta::default();
    };
    let mut meta = LogMeta::default();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("truncated_middle=") {
            meta.truncated = rest == "true";
        } else if let Some(rest) = line.strip_prefix("dropped_lines=") {
            meta.dropped = rest.parse().unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("lines=") {
            meta.lines = rest.parse().unwrap_or(0);
        }
    }
    meta
}

pub(super) fn write_meta(path: &Path, meta: LogMeta) -> AppResult<()> {
    let body = format!(
        "truncated_middle={}\ndropped_lines={}\nlines={}\n",
        meta.truncated, meta.dropped, meta.lines
    );
    let tmp = path.with_extension("meta.tmp");
    fs::write(&tmp, body)
        .map_err(|source| AppError::Runtime(format!("write {}: {source}", tmp.display())))?;
    fs::rename(&tmp, path).map_err(|source| {
        AppError::Runtime(format!(
            "rename {} -> {}: {source}",
            tmp.display(),
            path.display()
        ))
    })
}

pub(super) fn log_size(log_path: &Path, meta_path: &Path) -> AppResult<RunLogSize> {
    let meta = read_meta(meta_path);
    if !log_path.exists() {
        return Ok(RunLogSize {
            truncated_middle: meta.truncated,
            dropped_lines: meta.dropped,
            lines: meta.lines,
            bytes: 0,
        });
    }
    let bytes = fs::metadata(log_path)
        .map(|m| m.len())
        .map_err(|source| AppError::Runtime(format!("stat {}: {source}", log_path.display())))?;
    let lines = if meta.lines > 0 {
        meta.lines
    } else {
        count_lines(log_path)?
    };
    Ok(RunLogSize {
        lines,
        bytes,
        truncated_middle: meta.truncated,
        dropped_lines: meta.dropped,
    })
}

fn count_lines(path: &Path) -> AppResult<u64> {
    let mut n = 0_u64;
    for line in open_lines(path)? {
        line?;
        n = n.saturating_add(1);
    }
    Ok(n)
}

fn open_lines(path: &Path) -> AppResult<impl Iterator<Item = AppResult<String>>> {
    let file = File::open(path)
        .map_err(|source| AppError::Runtime(format!("open {}: {source}", path.display())))?;
    let display = path.display().to_string();
    Ok(BufReader::new(file).lines().map(move |line| {
        line.map_err(|source| AppError::Runtime(format!("read {display}: {source}")))
    }))
}

pub(super) fn read_range(
    log_path: &Path,
    meta_path: &Path,
    from: u64,
    count: usize,
) -> AppResult<Vec<RunLogLine>> {
    let meta = read_meta(meta_path);
    let from = from.max(1);
    let mut out = Vec::new();
    if meta.truncated && from <= meta.dropped.max(1) {
        out.push(truncation_marker(meta.dropped));
    }
    if !log_path.exists() || count == 0 {
        return Ok(out);
    }
    let start = from.max(meta.dropped.saturating_add(1));
    let mut file_index = 0_u64;
    let mut taken = 0_usize;
    for text in open_lines(log_path)? {
        let text = text?;
        file_index = file_index.saturating_add(1);
        let number = meta.dropped.saturating_add(file_index);
        if number < start {
            continue;
        }
        out.push(RunLogLine { number, text });
        taken = taken.saturating_add(1);
        if taken >= count {
            break;
        }
    }
    Ok(out)
}

pub(super) fn search_stream(
    log_path: &Path,
    meta_path: &Path,
    query: &str,
    max_hits: usize,
    context: usize,
) -> AppResult<Vec<RunLogLine>> {
    let meta = read_meta(meta_path);
    let mut out = Vec::new();
    if meta.truncated {
        out.push(truncation_marker(meta.dropped));
    }
    if !log_path.exists() || max_hits == 0 {
        return Ok(out);
    }
    let needle = query.to_ascii_lowercase();
    let mut ring: VecDeque<RunLogLine> = VecDeque::with_capacity(context.saturating_add(1));
    let mut pending_after = 0_usize;
    let mut hits = 0_usize;
    let mut emitted: Vec<(u64, String)> = Vec::new();
    let mut file_index = 0_u64;
    for text in open_lines(log_path)? {
        let text = text?;
        file_index = file_index.saturating_add(1);
        let number = meta.dropped.saturating_add(file_index);
        let entry = RunLogLine {
            number,
            text: text.clone(),
        };
        let is_hit = text.to_ascii_lowercase().contains(&needle);
        if is_hit && hits < max_hits {
            for prev in &ring {
                push_unique(&mut emitted, prev);
            }
            push_unique(&mut emitted, &entry);
            hits = hits.saturating_add(1);
            pending_after = context;
        } else if pending_after > 0 {
            push_unique(&mut emitted, &entry);
            pending_after -= 1;
        }
        if context > 0 {
            if ring.len() >= context {
                ring.pop_front();
            }
            ring.push_back(entry);
        }
        if hits >= max_hits && pending_after == 0 {
            break;
        }
    }
    out.extend(
        emitted
            .into_iter()
            .map(|(number, text)| RunLogLine { number, text }),
    );
    Ok(out)
}

fn truncation_marker(dropped: u64) -> RunLogLine {
    RunLogLine {
        number: 0,
        text: format!("{TRUNCATED_MIDDLE_MARKER} dropped {dropped} lines"),
    }
}

fn push_unique(out: &mut Vec<(u64, String)>, line: &RunLogLine) {
    if out.last().is_some_and(|(n, _)| *n == line.number) {
        return;
    }
    out.push((line.number, line.text.clone()));
}

pub(super) fn list_project_logs(
    dir: &Path,
) -> AppResult<Vec<(String, PathBuf, u64, time::OffsetDateTime)>> {
    Ok(iter_log_files(dir)?
        .into_iter()
        .map(|(path, meta)| {
            let modified = crate::run_log_prune::modified_at(&meta);
            let name = path
                .file_name()
                .map_or_default(|n| n.to_string_lossy().into_owned());
            (format!("command-logs/{name}"), path, meta.len(), modified)
        })
        .collect())
}

/// Lists `*.log` files under `dir` with metadata (empty when the dir is missing).
pub(super) fn iter_log_files(dir: &Path) -> AppResult<Vec<(PathBuf, fs::Metadata)>> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let entries = fs::read_dir(dir)
        .map_err(|source| AppError::Runtime(format!("read {}: {source}", dir.display())))?;
    for entry in entries {
        let entry = entry
            .map_err(|source| AppError::Runtime(format!("read {}: {source}", dir.display())))?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("log") {
            continue;
        }
        let meta = fs::metadata(&path)
            .map_err(|source| AppError::Runtime(format!("stat {}: {source}", path.display())))?;
        out.push((path, meta));
    }
    Ok(out)
}

pub(super) fn project_dir(root: &Path, project: ProjectId) -> PathBuf {
    root.join(project.to_string())
}

pub(super) fn log_path(root: &Path, project: ProjectId, id: CommandId) -> PathBuf {
    project_dir(root, project).join(format!("{id}.log"))
}

pub(super) fn meta_path(root: &Path, project: ProjectId, id: CommandId) -> PathBuf {
    project_dir(root, project).join(format!("{id}.meta"))
}
