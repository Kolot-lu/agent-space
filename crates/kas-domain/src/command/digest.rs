//! Budgeted result digest for a finished command run.

use super::{CommandProgress, CommandRun, CommandStatus, killer_label};
use time::OffsetDateTime;

/// Hard cap on the rendered digest size in bytes.
pub const DIGEST_BUDGET: usize = 4096;

/// Max failure names kept in a digest.
const MAX_FAILURES: usize = 20;

/// Max error lines kept in a digest.
const MAX_ERRORS: usize = 20;

/// Max bytes per error line text.
const ERROR_LINE_BYTES: usize = 300;

/// Max tail lines kept before budget trimming.
const MAX_TAIL: usize = 12;

/// Substrings that mark an error line (case-sensitive where noted).
pub const ERROR_PATTERNS: &[&str] = &[
    "error[",
    "error:",
    "Error:",
    "panicked at",
    "FAILED",
    "FAIL ",
    "✗",
    "Traceback (most recent call last)",
    "AssertionError",
    "npm ERR!",
    "fatal:",
];

/// Compact summary delivered as the result prompt for a finished run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandDigest {
    /// One-line status (`argv exited N after …`).
    pub status_line: String,
    /// Optional progress summary (`412 passed, 3 failed, …`).
    pub progress: Option<String>,
    /// Failing test names from the progress parser (≤ 20).
    pub failures: Vec<String>,
    /// Error lines with 1-based line numbers (≤ 20, each ≤ 300 B).
    pub error_lines: Vec<(u64, String)>,
    /// Last output lines (≤ 12 before budget trim).
    pub tail: Vec<String>,
    /// Total output lines seen for the run.
    pub total_lines: u64,
    /// Pointer to full-log MCP tools.
    pub more_hint: String,
}

/// Builds a digest from a finished run and collected output facts.
#[must_use]
pub fn build_digest(
    run: &CommandRun,
    failures: &[String],
    errors: &[(u64, String)],
    tail: &[String],
    total: u64,
) -> CommandDigest {
    let success = matches!(run.status(), CommandStatus::Exited { code: 0 });
    let failures = if success {
        Vec::new()
    } else {
        failures.iter().take(MAX_FAILURES).cloned().collect()
    };
    let error_lines = if success {
        Vec::new()
    } else {
        errors
            .iter()
            .take(MAX_ERRORS)
            .map(|(n, text)| (*n, truncate_bytes(text, ERROR_LINE_BYTES)))
            .collect()
    };
    let tail_limit = if success { 3 } else { MAX_TAIL };
    let tail: Vec<String> = tail.iter().rev().take(tail_limit).cloned().collect();
    let mut tail: Vec<String> = tail.into_iter().rev().collect();
    if success {
        tail.truncate(3);
    }
    CommandDigest {
        status_line: status_line(run),
        progress: progress_summary(run.progress()),
        failures,
        error_lines,
        tail,
        total_lines: total,
        more_hint: format!(
            "Full log: search_command_output(\"{}\", \"<query>\") · read_command_output(\"{}\", from, lines)",
            run.id(),
            run.id()
        ),
    }
}

/// Renders a digest under [`DIGEST_BUDGET`], dropping tail then errors then failures.
#[must_use]
pub fn render_digest(digest: &CommandDigest) -> String {
    let mut failures = digest.failures.clone();
    let mut errors = digest.error_lines.clone();
    let mut tail = digest.tail.clone();
    loop {
        let body = format_body(
            &digest.status_line,
            digest.progress.as_deref(),
            &failures,
            &errors,
            &tail,
            &digest.more_hint,
        );
        if body.len() <= DIGEST_BUDGET {
            return body;
        }
        if !tail.is_empty() {
            tail.pop();
            continue;
        }
        if !errors.is_empty() {
            errors.pop();
            continue;
        }
        if !failures.is_empty() {
            failures.pop();
            continue;
        }
        return truncate_bytes(&body, DIGEST_BUDGET);
    }
}

/// True when `line` matches any [`ERROR_PATTERNS`] entry.
#[must_use]
pub fn line_matches_error(line: &str) -> bool {
    ERROR_PATTERNS.iter().any(|pattern| line.contains(pattern))
}

fn format_body(
    status: &str,
    progress: Option<&str>,
    failures: &[String],
    errors: &[(u64, String)],
    tail: &[String],
    more_hint: &str,
) -> String {
    let mut lines = Vec::new();
    lines.push(status.to_owned());
    if let Some(progress) = progress {
        lines.push(progress.to_owned());
    }
    if !failures.is_empty() {
        lines.push("failures:".to_owned());
        for name in failures {
            lines.push(format!("  {name}"));
        }
    }
    if !errors.is_empty() {
        lines.push("errors:".to_owned());
        for (n, text) in errors {
            lines.push(format!("  L{n}: {text}"));
        }
    }
    if !tail.is_empty() {
        lines.push("--- last output ---".to_owned());
        lines.extend(tail.iter().cloned());
        lines.push("---".to_owned());
    }
    lines.push(more_hint.to_owned());
    lines.join("\n")
}

fn status_line(run: &CommandRun) -> String {
    let argv = shell_join(run.argv());
    let duration = format_duration(run.started_at(), run.finished_at(), run.queued_at());
    match run.status() {
        CommandStatus::Exited { code } => {
            format!("{argv} exited {code} after {duration}")
        }
        CommandStatus::Failed { message } => {
            format!("{argv} failed after {duration}: {message}")
        }
        CommandStatus::Killed { by, reason } => {
            format!(
                "{argv} killed by {} after {duration}: {reason}",
                killer_label(by)
            )
        }
        CommandStatus::Cancelled { by } => {
            format!("{argv} cancelled by {} after {duration}", killer_label(by))
        }
        CommandStatus::Queued { .. } | CommandStatus::Running { .. } => {
            format!("{argv} still active after {duration}")
        }
    }
}

fn progress_summary(progress: Option<&CommandProgress>) -> Option<String> {
    match progress? {
        CommandProgress::Tests {
            passed,
            failed,
            skipped,
            total,
        } => {
            let of = total.map_or_default(|t| format!(" of {t}"));
            Some(format!(
                "progress: {passed} passed, {failed} failed, {skipped} skipped{of}"
            ))
        }
        CommandProgress::Build { done, total } => {
            let of = total.map_or_default(|t| format!(" of {t}"));
            Some(format!("progress: {done} built{of}"))
        }
    }
}

fn format_duration(
    started: Option<OffsetDateTime>,
    finished: Option<OffsetDateTime>,
    queued: OffsetDateTime,
) -> String {
    let start = started.unwrap_or(queued);
    let end = finished.unwrap_or(start);
    let secs = (end - start).whole_seconds().max(0);
    let minutes = secs / 60;
    let rem = secs % 60;
    if minutes > 0 {
        format!("{minutes}m {rem}s")
    } else {
        format!("{rem}s")
    }
}

fn shell_join(argv: &[String]) -> String {
    argv.iter()
        .map(|arg| {
            if arg.is_empty() || arg.contains(char::is_whitespace) {
                format!("\"{arg}\"")
            } else {
                arg.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Truncates `text` to at most `max` bytes on a UTF-8 boundary.
#[must_use]
pub fn truncate_bytes(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_owned();
    }
    let mut end = max;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

#[cfg(test)]
#[path = "digest_tests.rs"]
mod tests;
