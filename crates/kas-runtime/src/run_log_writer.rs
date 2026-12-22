//! Per-run file writer: one open `BufWriter`, byte-counter roll, background thread.

use crate::run_log_io::{LogMeta, log_path, meta_path, project_dir, read_meta, write_meta};
use kas_app::{AppError, AppResult, RUN_LOG_FLUSH_BYTES, RUN_LOG_FLUSH_INTERVAL, RunLogWriter};
use kas_domain::{CommandId, ProjectId};
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::Instant;

/// Opens the log file once and writes on a dedicated OS thread (channel from async).
pub(super) struct ChannelRunLogWriter {
    tx: Option<Sender<String>>,
    join: Option<JoinHandle<AppResult<()>>>,
}

impl ChannelRunLogWriter {
    pub(super) fn spawn(
        root: &Path,
        project: ProjectId,
        id: CommandId,
        max_bytes: u64,
        tail_bytes: u64,
    ) -> AppResult<Self> {
        let dir = project_dir(root, project);
        fs::create_dir_all(&dir)
            .map_err(|source| AppError::Runtime(format!("create {}: {source}", dir.display())))?;
        let path = log_path(root, project, id);
        let meta = meta_path(root, project, id);
        let (tx, rx) = mpsc::channel::<String>();
        let join = std::thread::Builder::new()
            .name(format!("kas-run-log-{id}"))
            .spawn(move || writer_loop(&rx, path, meta, max_bytes, tail_bytes))
            .map_err(|source| AppError::Runtime(format!("spawn run log writer: {source}")))?;
        Ok(Self {
            tx: Some(tx),
            join: Some(join),
        })
    }
}

impl RunLogWriter for ChannelRunLogWriter {
    fn write_line(&mut self, line: String) -> AppResult<()> {
        let Some(tx) = &self.tx else {
            return Err(AppError::Runtime("run log writer already finished".into()));
        };
        tx.send(line)
            .map_err(|_| AppError::Runtime("run log writer stopped".into()))
    }

    fn finish(mut self: Box<Self>) -> AppResult<()> {
        self.tx.take();
        match self.join.take() {
            Some(join) => join
                .join()
                .unwrap_or_else(|_| Err(AppError::Runtime("run log writer panicked".into()))),
            None => Ok(()),
        }
    }
}

struct Inner {
    path: PathBuf,
    meta_path: PathBuf,
    writer: Option<BufWriter<File>>,
    written_bytes: u64,
    lines: u64,
    truncated: bool,
    dropped: u64,
    max_bytes: u64,
    tail_bytes: u64,
    since_flush: u64,
    last_flush: Instant,
}

fn writer_loop(
    rx: &Receiver<String>,
    path: PathBuf,
    meta_path: PathBuf,
    max_bytes: u64,
    tail_bytes: u64,
) -> AppResult<()> {
    let mut inner = Inner::open(path, meta_path, max_bytes, tail_bytes)?;
    loop {
        match rx.recv_timeout(RUN_LOG_FLUSH_INTERVAL) {
            Ok(line) => inner.write_line(&line)?,
            Err(RecvTimeoutError::Timeout) => {
                if inner.since_flush > 0 {
                    inner.flush_only()?;
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    inner.finish()
}

impl Inner {
    fn open(path: PathBuf, meta_path: PathBuf, max_bytes: u64, tail_bytes: u64) -> AppResult<Self> {
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|source| AppError::Runtime(format!("open {}: {source}", path.display())))?;
        let written_bytes = file.metadata().map_or(0, |m| m.len());
        let prior = read_meta(&meta_path);
        Ok(Self {
            path,
            meta_path,
            writer: Some(BufWriter::new(file)),
            written_bytes,
            lines: prior.lines,
            truncated: prior.truncated,
            dropped: prior.dropped,
            max_bytes,
            tail_bytes,
            since_flush: 0,
            last_flush: Instant::now(),
        })
    }

    fn write_line(&mut self, line: &str) -> AppResult<()> {
        let writer = self.writer.as_mut().ok_or_else(|| {
            AppError::Runtime(format!("writer closed for {}", self.path.display()))
        })?;
        writeln!(writer, "{line}").map_err(|source| {
            AppError::Runtime(format!("write {}: {source}", self.path.display()))
        })?;
        let add = line.len() as u64 + 1;
        self.written_bytes = self.written_bytes.saturating_add(add);
        self.since_flush = self.since_flush.saturating_add(add);
        self.lines = self.lines.saturating_add(1);
        if self.written_bytes > self.max_bytes {
            self.roll()?;
        } else if self.since_flush >= RUN_LOG_FLUSH_BYTES
            || self.last_flush.elapsed() >= RUN_LOG_FLUSH_INTERVAL
        {
            self.flush_only()?;
        }
        Ok(())
    }

    fn flush_only(&mut self) -> AppResult<()> {
        if let Some(writer) = self.writer.as_mut() {
            writer.flush().map_err(|source| {
                AppError::Runtime(format!("flush {}: {source}", self.path.display()))
            })?;
        }
        self.since_flush = 0;
        self.last_flush = Instant::now();
        write_meta(
            &self.meta_path,
            LogMeta {
                truncated: self.truncated,
                dropped: self.dropped,
                lines: self.lines,
            },
        )
    }

    fn finish(mut self) -> AppResult<()> {
        self.flush_only()
    }

    fn roll(&mut self) -> AppResult<()> {
        if let Some(mut writer) = self.writer.take() {
            writer.flush().map_err(|source| {
                AppError::Runtime(format!("flush {}: {source}", self.path.display()))
            })?;
            drop(writer);
        }
        let (kept, kept_lines) = roll_file(&self.path, self.written_bytes, self.tail_bytes)?;
        self.dropped = self.lines.saturating_sub(kept_lines);
        self.truncated = true;
        self.written_bytes = kept;
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|source| {
                AppError::Runtime(format!("reopen {}: {source}", self.path.display()))
            })?;
        self.writer = Some(BufWriter::new(file));
        self.since_flush = 0;
        self.last_flush = Instant::now();
        write_meta(
            &self.meta_path,
            LogMeta {
                truncated: true,
                dropped: self.dropped,
                lines: self.lines,
            },
        )
    }
}

fn roll_file(path: &Path, written: u64, tail_bytes: u64) -> AppResult<(u64, u64)> {
    let keep = tail_bytes.min(written);
    let mut file = File::open(path)
        .map_err(|source| AppError::Runtime(format!("open {}: {source}", path.display())))?;
    file.seek(SeekFrom::End(-(i64::try_from(keep).unwrap_or(i64::MAX))))
        .map_err(|source| AppError::Runtime(format!("seek {}: {source}", path.display())))?;
    let mut tail = Vec::with_capacity(usize::try_from(keep).unwrap_or(usize::MAX));
    file.read_to_end(&mut tail)
        .map_err(|source| AppError::Runtime(format!("read {}: {source}", path.display())))?;
    let start = tail.iter().position(|b| *b == b'\n').map_or(0, |i| i + 1);
    let kept = &tail[start..];
    let mut kept_lines = 0_u64;
    for byte in kept {
        if *byte == b'\n' {
            kept_lines = kept_lines.saturating_add(1);
        }
    }
    fs::write(path, kept)
        .map_err(|source| AppError::Runtime(format!("rewrite {}: {source}", path.display())))?;
    Ok((kept.len() as u64, kept_lines))
}
