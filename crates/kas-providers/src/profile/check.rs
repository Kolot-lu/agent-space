//! Doctor / login probe argv relative to a resolved binary.

use std::path::PathBuf;

/// Doctor / login probe argv relative to a resolved binary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckCommand {
    /// Executable path or bare name (e.g. `cursor-agent`, `claude`).
    binary: PathBuf,
    /// Arguments after the binary (e.g. `status --format json`).
    args: Vec<String>,
}

impl CheckCommand {
    /// Builds a check command.
    #[must_use]
    pub fn new(binary: PathBuf, args: Vec<String>) -> Self {
        Self { binary, args }
    }

    /// Executable path or name.
    #[must_use]
    pub fn binary(&self) -> &PathBuf {
        &self.binary
    }

    /// Arguments after the binary.
    #[must_use]
    pub fn args(&self) -> &[String] {
        &self.args
    }
}
