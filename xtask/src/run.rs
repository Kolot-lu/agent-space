//! Command execution, timing and human-readable failures for xtask steps.

use std::ffi::OsStr;
use std::io;
use std::process::{Command, ExitStatus};
use std::time::{Duration, Instant};

/// Failure while preparing or running an external command.
#[derive(Debug)]
pub(crate) enum Error {
    /// The binary was not found on `PATH`.
    MissingTool {
        /// Binary that was missing.
        tool: String,
        /// Suggested install command.
        install: String,
    },
    /// The process started but exited non-zero.
    Failed {
        /// Display name of the step.
        step: String,
        /// Status returned by the process.
        status: ExitStatus,
    },
    /// Spawning the process failed for a reason other than a missing binary.
    Io {
        /// Display name of the step.
        step: String,
        /// Underlying I/O error.
        source: io::Error,
    },
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingTool { tool, install } => {
                write!(f, "missing `{tool}`; install with: {install}")
            }
            Self::Failed { step, status } => write!(f, "step `{step}` failed with {status}"),
            Self::Io { step, source } => write!(f, "step `{step}` could not start: {source}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::MissingTool { .. } | Self::Failed { .. } => None,
        }
    }
}

/// Suggested install command for a known optional tool.
pub(crate) fn install_hint(tool: &str) -> String {
    match tool {
        "cargo-machete" => "cargo binstall cargo-machete".to_owned(),
        "cargo-deny" => "cargo binstall cargo-deny".to_owned(),
        "jscpd" => "npm i -g jscpd".to_owned(),
        "cargo-nextest" => "cargo binstall cargo-nextest".to_owned(),
        other => format!("install `{other}` and ensure it is on PATH"),
    }
}

/// True when `tool` resolves on `PATH` (runs `--version` quietly).
pub(crate) fn tool_is_available(tool: &str) -> bool {
    Command::new(tool)
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Run `command`, inherit stdio, and return wall-clock duration on success.
pub(crate) fn run_command(step: &str, mut command: Command) -> Result<Duration, Error> {
    let program = command.get_program().to_owned();
    let started = Instant::now();
    let status = match command.status() {
        Ok(status) => status,
        Err(source) if source.kind() == io::ErrorKind::NotFound => {
            let tool = program.to_string_lossy().into_owned();
            return Err(Error::MissingTool {
                tool: tool.clone(),
                install: install_hint(&tool),
            });
        }
        Err(source) => {
            return Err(Error::Io {
                step: step.to_owned(),
                source,
            });
        }
    };
    if status.success() {
        Ok(started.elapsed())
    } else {
        Err(Error::Failed {
            step: step.to_owned(),
            status,
        })
    }
}

/// Format a duration as seconds with one fractional digit.
pub(crate) fn format_duration(duration: Duration) -> String {
    format!("{:.1}s", duration.as_secs_f64())
}

/// Build a `cargo` invocation with the given arguments.
pub(crate) fn cargo_command<I, S>(args: I) -> Command
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut command = Command::new("cargo");
    command.args(args);
    command
}

/// Build a `cargo` invocation and append `--jobs N`.
pub(crate) fn cargo_with_jobs<I, S>(args: I, jobs: u32) -> Command
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut command = cargo_command(args);
    command.arg("--jobs").arg(jobs.to_string());
    command
}
