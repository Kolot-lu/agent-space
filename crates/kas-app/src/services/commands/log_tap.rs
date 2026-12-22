//! Collect digest inputs and drive a per-run [`crate::ports::RunLogWriter`].

use super::CommandService;
use crate::AppError;
use crate::ports::{ProgressParser, RunLogWriter};
use kas_domain::{CommandId, CommandRun, line_matches_error, truncate_bytes};
use std::collections::VecDeque;

/// Max error lines collected for the result digest.
const MAX_ERRORS: usize = 20;

/// Max bytes kept per collected error line.
const ERROR_LINE_BYTES: usize = 300;

/// Live collectors for one run's digest inputs.
#[derive(Debug, Default)]
pub(super) struct DigestTap {
    /// 1-based line counter.
    pub total_lines: u64,
    /// Error lines with numbers (failed runs only at render time).
    pub errors: Vec<(u64, String)>,
    /// Rolling last lines for the digest tail.
    pub tail: VecDeque<String>,
    /// Printed bytes (`line.len() + 1` per line) before the log cap.
    pub raw_bytes: u64,
}

impl DigestTap {
    const TAIL_KEEP: usize = 12;

    pub(super) fn on_line(&mut self, line: &str) {
        self.total_lines = self.total_lines.saturating_add(1);
        self.raw_bytes = self
            .raw_bytes
            .saturating_add(line.len() as u64)
            .saturating_add(1);
        if self.errors.len() < MAX_ERRORS && line_matches_error(line) {
            self.errors
                .push((self.total_lines, truncate_bytes(line, ERROR_LINE_BYTES)));
        }
        if self.tail.len() == Self::TAIL_KEEP {
            self.tail.pop_front();
        }
        self.tail.push_back(line.to_owned());
    }

    pub(super) fn tail_vec(&self) -> Vec<String> {
        self.tail.iter().cloned().collect()
    }
}

/// Opens a run-log writer once for `run`, when a store is wired.
pub(super) fn open_log_writer(
    service: &CommandService,
    run: &CommandRun,
) -> Option<Box<dyn RunLogWriter>> {
    let store = service.deps.run_logs.as_ref()?;
    match store.open(run) {
        Ok(writer) => Some(writer),
        Err(err) => {
            tracing::warn!(id = %run.id(), %err, "command run log open failed");
            None
        }
    }
}

/// Queues one masked line on the open writer (no service-state lock).
pub(super) fn write_log_line(
    writer: &mut Option<Box<dyn RunLogWriter>>,
    id: CommandId,
    line: String,
) {
    let Some(w) = writer.as_mut() else {
        return;
    };
    if let Err(err) = w.write_line(line) {
        tracing::warn!(%id, %err, "command run log write failed");
        *writer = None;
    }
}

/// Flushes and closes the writer off the async runtime (join may wait on disk I/O).
pub(super) async fn finish_log_writer(writer: Option<Box<dyn RunLogWriter>>, id: CommandId) {
    let Some(writer) = writer else {
        return;
    };
    let result = tokio::task::spawn_blocking(move || writer.finish())
        .await
        .unwrap_or_else(|err| Err(AppError::Runtime(format!("run log finish join: {err}"))));
    if let Err(err) = result {
        tracing::warn!(%id, %err, "command run log finish failed");
    }
}

/// Loads failure names from the parser after the output loop.
pub(super) fn parser_failures(parser: Option<&dyn ProgressParser>) -> Vec<String> {
    parser.map_or_else(Vec::new, ProgressParser::failures)
}

/// Builds the digest body for a finished run.
pub(super) fn digest_body(run: &CommandRun, failures: &[String], tap: &DigestTap) -> String {
    let digest =
        kas_domain::build_digest(run, failures, &tap.errors, &tap.tail_vec(), tap.total_lines);
    kas_domain::render_digest(&digest)
}
