//! Starting a program that outlives the process that started it.

use crate::RuntimeError;
use std::ffi::OsString;
use std::path::Path;
use std::process::{Child, Command, Stdio};

/// What [`spawn_detached`] starts.
#[derive(Debug, Clone, Default)]
pub struct DetachedSpec<'a> {
    /// Arguments after the program.
    pub args: &'a [OsString],
    /// Extra environment variables for the child.
    pub envs: &'a [(&'a str, &'a str)],
    /// File that receives stdout and stderr (appended, created with its folder). `None` keeps the
    /// caller's streams.
    pub log: Option<&'a Path>,
}

/// Starts `program` outside the caller's process group, so a signal or kill aimed at the caller's
/// group (a terminal's Ctrl+C, an app tearing down its children) does not reach it.
///
/// Unix: a process group of its own. Windows: no console window (also for the console programs
/// it runs, which share its hidden console), a new process group, and out of the caller's job
/// object when the job allows it; when it does not, the child starts inside the job and the log
/// says so. Stdin is closed.
///
/// # Errors
/// Fails when the log file cannot be opened or the program cannot start.
pub fn spawn_detached(program: &Path, spec: &DetachedSpec<'_>) -> Result<Child, RuntimeError> {
    let mut command = Command::new(program);
    command.args(spec.args).stdin(Stdio::null());
    for (key, value) in spec.envs {
        command.env(key, value);
    }
    if let Some(log) = spec.log {
        let (out, err) = log_streams(log)?;
        command.stdout(out).stderr(err);
    }
    start(&mut command, spec.log)
}

fn log_streams(log: &Path) -> Result<(Stdio, Stdio), RuntimeError> {
    if let Some(parent) = log.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|source| RuntimeError::io("create the log folder", source))?;
    }
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .map_err(|source| RuntimeError::io("open the log file", source))?;
    let copy = file
        .try_clone()
        .map_err(|source| RuntimeError::io("open the log file", source))?;
    Ok((Stdio::from(file), Stdio::from(copy)))
}

#[cfg(unix)]
fn start(command: &mut Command, _log: Option<&Path>) -> Result<Child, RuntimeError> {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
    command
        .spawn()
        .map_err(|source| RuntimeError::io("start a detached process", source))
}

#[cfg(windows)]
fn start(command: &mut Command, log: Option<&Path>) -> Result<Child, RuntimeError> {
    use std::os::windows::process::CommandExt;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let base = CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP;
    command.creation_flags(base | CREATE_BREAKAWAY_FROM_JOB);
    match command.spawn() {
        Ok(child) => Ok(child),
        // A job without JOB_OBJECT_LIMIT_BREAKAWAY_OK refuses the breakaway: start inside it,
        // where closing the job (the app quitting) still ends the child.
        Err(error) => {
            let note = format!(
                "could not leave the parent's job object ({error}); starting inside it, so \
                 closing the app may stop this process"
            );
            tracing::warn!("{note}");
            if let Some(path) = log {
                append_line(path, &note);
            }
            command.creation_flags(base);
            command
                .spawn()
                .map_err(|source| RuntimeError::io("start a detached process", source))
        }
    }
}

/// Best effort: a note the child's log should carry.
#[cfg(windows)]
fn append_line(path: &Path, line: &str) {
    use std::io::Write;
    let written = std::fs::OpenOptions::new()
        .append(true)
        .open(path)
        .and_then(|mut file| writeln!(file, "WARN {line}"));
    if let Err(error) = written {
        tracing::warn!(%error, "could not write to the log file");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn child_gets_its_own_group_and_writes_to_the_log() {
        let dir = tempfile::tempdir().expect("tempdir");
        let log = dir.path().join("logs").join("out.log");
        let args = [
            OsString::from("-c"),
            OsString::from("echo \"$KAS_TEST_VALUE\"; echo oops >&2; ps -o pgid= -p $$"),
        ];
        let envs = [("KAS_TEST_VALUE", "hello")];
        let spec = DetachedSpec {
            args: &args,
            envs: &envs,
            log: Some(&log),
        };
        let mut child = spawn_detached(Path::new("/bin/sh"), &spec).expect("spawn");
        let pid = child.id();
        assert!(child.wait().expect("wait").success());
        let text = std::fs::read_to_string(&log).expect("log");
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        assert_eq!(lines[..2], ["hello", "oops"], "{text}");
        assert_eq!(
            lines[2],
            pid.to_string(),
            "the child leads its own group: {text}"
        );
    }

    #[test]
    fn missing_program_is_an_error() {
        let spec = DetachedSpec::default();
        let err = spawn_detached(Path::new("/nonexistent/kas-test-binary"), &spec);
        assert!(err.is_err());
    }
}
