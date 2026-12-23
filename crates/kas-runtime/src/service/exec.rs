//! Steps a service manager runs and the injected command runner.

use crate::RuntimeError;
use std::path::PathBuf;
use std::process::Command;

/// One command line: program and arguments, never a shell string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cmd {
    /// Program to run.
    pub program: String,
    /// Arguments.
    pub args: Vec<String>,
}

impl Cmd {
    /// Builds a command from string slices.
    #[must_use]
    pub fn new(program: &str, args: &[&str]) -> Self {
        Self {
            program: program.to_owned(),
            args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        }
    }

    /// The command as one line for display (`dry-run`); not meant to be run by a shell.
    #[must_use]
    pub fn display(&self) -> String {
        std::iter::once(self.program.as_str())
            .chain(self.args.iter().map(String::as_str))
            .map(|word| {
                if word.is_empty() || word.contains(char::is_whitespace) {
                    format!("\"{word}\"")
                } else {
                    word.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// One thing an install or uninstall does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Write a file (parent folders are created).
    Write(PathBuf, Vec<u8>),
    /// Remove a file; a missing file is fine.
    Remove(PathBuf),
    /// Run a command that must succeed.
    Run(Cmd),
    /// Run a command whose failure is ignored (stopping something that may not run).
    TryRun(Cmd),
}

/// Result of a finished command.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExecOutput {
    /// Exit code was zero.
    pub success: bool,
    /// Captured standard output.
    pub stdout: String,
    /// Captured standard error.
    pub stderr: String,
}

/// Runs a command to completion. Injected so tests never start `launchctl` or `systemctl`.
pub trait CommandExec {
    /// Runs `cmd` and captures its output.
    ///
    /// # Errors
    /// Fails when the program cannot be started.
    fn run(&self, cmd: &Cmd) -> Result<ExecOutput, RuntimeError>;
}

/// Runs real processes.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemExec;

impl CommandExec for SystemExec {
    fn run(&self, cmd: &Cmd) -> Result<ExecOutput, RuntimeError> {
        let output = Command::new(&cmd.program)
            .args(&cmd.args)
            .output()
            .map_err(|source| RuntimeError::io(format!("run {}", cmd.program), source))?;
        Ok(ExecOutput {
            success: output.status.success(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }
}
