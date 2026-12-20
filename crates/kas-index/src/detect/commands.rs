//! Test, lint, build and format commands inferred from manifests.

use super::commands_pkg::package_commands;
use super::walk::{FileHit, Scan, read_hit};
use crate::error::IndexError;
use std::path::{Path, PathBuf};

/// Kind of project command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CommandKind {
    /// Test runner.
    Test,
    /// Linter or `check` target.
    Lint,
    /// Build.
    Build,
    /// Formatter.
    Format,
}

/// One inferred command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandFound {
    /// Command class.
    pub kind: CommandKind,
    /// Shell-free command line to run.
    pub command: String,
    /// Manifest the command came from, relative to the repository root.
    pub source: PathBuf,
}

/// Collects commands from package scripts, Cargo, Make, just, pytest and Go.
pub(crate) fn detect_commands(root: &Path, scan: &Scan) -> Result<Vec<CommandFound>, IndexError> {
    let mut found = Vec::new();
    for file in &scan.files {
        collect_from_file(root, file, &mut found)?;
    }
    found.sort_by(|left, right| {
        left.source
            .cmp(&right.source)
            .then(left.kind.cmp(&right.kind))
            .then(left.command.cmp(&right.command))
    });
    Ok(found)
}

fn collect_from_file(
    root: &Path,
    file: &FileHit,
    found: &mut Vec<CommandFound>,
) -> Result<(), IndexError> {
    match file.name.as_str() {
        "package.json" => package_commands(root, file, found),
        "Cargo.toml" => {
            found.push(cmd(CommandKind::Test, "cargo test", file));
            found.push(cmd(CommandKind::Lint, "cargo clippy", file));
            found.push(cmd(CommandKind::Format, "cargo fmt --check", file));
            Ok(())
        }
        "Makefile" | "makefile" => make_commands(file, "make", found),
        "justfile" | "Justfile" | ".justfile" => make_commands(file, "just", found),
        "pyproject.toml" => python_commands(file, found),
        "go.mod" => {
            found.push(cmd(CommandKind::Test, "go test ./...", file));
            Ok(())
        }
        _ => Ok(()),
    }
}

fn make_commands(
    file: &FileHit,
    runner: &str,
    found: &mut Vec<CommandFound>,
) -> Result<(), IndexError> {
    let Some(text) = read_hit(file)? else {
        return Ok(());
    };
    for (target, kind) in [
        ("test", CommandKind::Test),
        ("lint", CommandKind::Lint),
        ("check", CommandKind::Lint),
    ] {
        if has_target(&text, target) {
            found.push(cmd(kind, &format!("{runner} {target}"), file));
        }
    }
    Ok(())
}

fn python_commands(file: &FileHit, found: &mut Vec<CommandFound>) -> Result<(), IndexError> {
    let Some(text) = read_hit(file)? else {
        return Ok(());
    };
    if text.contains("pytest") {
        found.push(cmd(CommandKind::Test, "pytest", file));
    }
    Ok(())
}

fn has_target(text: &str, target: &str) -> bool {
    text.lines().any(|raw| {
        let line = raw.trim_start();
        !line.starts_with('#')
            && line
                .strip_prefix(target)
                .is_some_and(|rest| rest.trim_start().starts_with(':'))
    })
}

pub(super) fn cmd(kind: CommandKind, command: &str, file: &FileHit) -> CommandFound {
    CommandFound {
        kind,
        command: command.to_owned(),
        source: file.rel.clone(),
    }
}
