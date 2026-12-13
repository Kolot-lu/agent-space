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
    /// An in-process CI check failed.
    InProcess {
        /// Display name of the step.
        step: String,
        /// Human-readable failure details.
        message: String,
    },
    /// The host OS has no nsh `--target` mapping.
    UnsupportedOs {
        /// `std::env::consts::OS` value.
        os: String,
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
            Self::InProcess { step, message } => write!(f, "step `{step}` failed: {message}"),
            Self::UnsupportedOs { os } => write!(
                f,
                "unsupported host OS `{os}`; nsh --target is macos, linux, or windows"
            ),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::MissingTool { .. }
            | Self::Failed { .. }
            | Self::InProcess { .. }
            | Self::UnsupportedOs { .. } => None,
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
        "nsh" => "install from https://nsh.dev and ensure `nsh` is on PATH".to_owned(),
        other => format!("install `{other}` and ensure it is on PATH"),
    }
}

/// Whether `tool` is installed via npm (needs the Windows `.cmd` shim workaround).
fn is_npm_tool(tool: &str) -> bool {
    matches!(tool, "jscpd")
}

/// Builds a command for an npm-installed CLI.
///
/// On Windows, `npm i -g` installs a `*.cmd` shim; `Command::new(tool)` only resolves
/// `.exe`, so we invoke through `cmd /C` instead. Elsewhere the binary runs directly.
pub(crate) fn npm_tool_command(tool: &str) -> Command {
    if cfg!(windows) {
        let mut command = Command::new("cmd");
        command.args(["/C", tool]);
        command
    } else {
        Command::new(tool)
    }
}

/// True when `tool` resolves on `PATH` (runs `--version` quietly).
pub(crate) fn tool_is_available(tool: &str) -> bool {
    let mut command = if is_npm_tool(tool) {
        npm_tool_command(tool)
    } else {
        Command::new(tool)
    };
    command
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Run `command`, inherit stdio, and return wall-clock duration on success.
pub(crate) fn run_command(step: &str, command: Command) -> Result<Duration, Error> {
    let started = Instant::now();
    let status = run_command_status(step, command)?;
    if status.success() {
        Ok(started.elapsed())
    } else {
        Err(Error::Failed {
            step: step.to_owned(),
            status,
        })
    }
}

/// Run `command`, inherit stdio, and return the process status (including non-zero exits).
///
/// Missing binaries and spawn failures are still errors; a finished process is `Ok`.
pub(crate) fn run_command_status(step: &str, mut command: Command) -> Result<ExitStatus, Error> {
    let program = command.get_program().to_owned();
    match command.status() {
        Ok(status) => Ok(status),
        Err(source) if source.kind() == io::ErrorKind::NotFound => {
            let tool = program.to_string_lossy().into_owned();
            Err(Error::MissingTool {
                tool: tool.clone(),
                install: install_hint(&tool),
            })
        }
        Err(source) => Err(Error::Io {
            step: step.to_owned(),
            source,
        }),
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

#[cfg(test)]
mod tests {
    use super::npm_tool_command;

    #[test]
    fn npm_tool_command_uses_cmd_shim_on_windows() {
        let command = npm_tool_command("jscpd");
        if cfg!(windows) {
            assert_eq!(command.get_program(), "cmd");
            let args: Vec<_> = command.get_args().collect();
            assert_eq!(args, ["/C", "jscpd"]);
        } else {
            assert_eq!(command.get_program(), "jscpd");
            assert!(command.get_args().next().is_none());
        }
    }
}
