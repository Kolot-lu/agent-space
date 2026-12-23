//! Install, remove, start, stop and inspect the daemon service on each OS.

use super::{
    Cmd, CommandExec, LAUNCHD_LABEL, SYSTEMD_UNIT, ServiceEnv, ServiceKind, Step, TASK_NAME,
};
use crate::RuntimeError;
use std::path::{Path, PathBuf};

/// What `status` found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceState {
    /// The unit or task exists.
    pub installed: bool,
    /// The daemon process is running under it.
    pub running: bool,
    /// Short text from the OS tool.
    pub detail: String,
}

/// Where `kas service logs` reads from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogSource {
    /// Log files to tail.
    Files(Vec<PathBuf>),
    /// A command that prints the log.
    Run(Cmd),
}

/// Builds and runs the steps for one [`ServiceKind`].
pub struct ServiceManager<'a> {
    pub(super) kind: ServiceKind,
    pub(super) env: &'a ServiceEnv,
    pub(super) exec: &'a dyn CommandExec,
}

impl<'a> ServiceManager<'a> {
    /// A manager for `kind` that runs commands through `exec`.
    #[must_use]
    pub fn new(kind: ServiceKind, env: &'a ServiceEnv, exec: &'a dyn CommandExec) -> Self {
        Self { kind, env, exec }
    }

    pub(super) fn unit_path(&self, data_dir: &Path) -> PathBuf {
        self.kind.unit_path(self.env, data_dir)
    }

    pub(super) fn launchd_domain(&self) -> Result<String, RuntimeError> {
        let uid = self
            .env
            .uid
            .ok_or_else(|| RuntimeError::message("cannot find the user id for launchd"))?;
        Ok(format!("gui/{uid}"))
    }

    pub(super) fn systemctl(&self, rest: &[&str]) -> Cmd {
        let user: &[&str] = if self.kind == ServiceKind::SystemdUser {
            &["--user"]
        } else {
            &[]
        };
        Cmd::new("systemctl", &[user, rest].concat())
    }

    pub(super) fn schtasks(rest: &[&str]) -> Cmd {
        Cmd::new("schtasks", rest)
    }

    /// Runs the steps in order.
    ///
    /// # Errors
    /// Fails on the first file error or on a [`Step::Run`] that exits non-zero.
    pub fn apply(&self, steps: &[Step]) -> Result<(), RuntimeError> {
        for step in steps {
            match step {
                Step::Write(path, bytes) => {
                    if let Some(parent) = path.parent() {
                        std::fs::create_dir_all(parent).map_err(|e| {
                            RuntimeError::io(format!("create {}", parent.display()), e)
                        })?;
                    }
                    std::fs::write(path, bytes)
                        .map_err(|e| RuntimeError::io(format!("write {}", path.display()), e))?;
                }
                Step::Remove(path) => match std::fs::remove_file(path) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => {
                        return Err(RuntimeError::io(format!("remove {}", path.display()), e));
                    }
                },
                Step::Run(cmd) => {
                    let out = self.exec.run(cmd)?;
                    if !out.success {
                        return Err(RuntimeError::message(format!(
                            "`{}` failed: {}",
                            cmd.display(),
                            out.stderr.trim()
                        )));
                    }
                }
                Step::TryRun(cmd) => {
                    let _ = self.exec.run(cmd);
                }
            }
        }
        Ok(())
    }

    /// Asks the OS whether the service is installed and running.
    ///
    /// # Errors
    /// Fails when the OS tool cannot be started or launchd's user id is unknown.
    pub fn status(&self, data_dir: &Path) -> Result<ServiceState, RuntimeError> {
        let exists = self.unit_path(data_dir).exists();
        Ok(match self.kind {
            ServiceKind::Launchd => {
                let target = format!("{}/{LAUNCHD_LABEL}", self.launchd_domain()?);
                let out = self.exec.run(&Cmd::new("launchctl", &["print", &target]))?;
                ServiceState {
                    installed: exists,
                    running: out.success && out.stdout.contains("state = running"),
                    detail: if out.success { "loaded" } else { "not loaded" }.to_owned(),
                }
            }
            ServiceKind::SystemdUser | ServiceKind::SystemdSystem => {
                let out = self
                    .exec
                    .run(&self.systemctl(&["is-active", SYSTEMD_UNIT]))?;
                ServiceState {
                    installed: exists,
                    running: out.success && out.stdout.trim() == "active",
                    detail: out.stdout.trim().to_owned(),
                }
            }
            ServiceKind::TaskScheduler => {
                let out = self.exec.run(&Self::schtasks(&[
                    "/Query", "/TN", TASK_NAME, "/FO", "LIST", "/V",
                ]))?;
                ServiceState {
                    installed: out.success,
                    running: out.success && out.stdout.contains("Running"),
                    detail: out.stdout.trim().to_owned(),
                }
            }
        })
    }

    /// For a Linux user unit: the one-line hint to enable linger, or `None` when it is on.
    ///
    /// # Errors
    /// Fails when `loginctl` cannot be started.
    pub fn linger_hint(&self) -> Result<Option<String>, RuntimeError> {
        if self.kind != ServiceKind::SystemdUser {
            return Ok(None);
        }
        let user = &self.env.user;
        let out = self.exec.run(&Cmd::new(
            "loginctl",
            &["show-user", user, "--property=Linger"],
        ))?;
        if out.success && out.stdout.trim() == "Linger=yes" {
            return Ok(None);
        }
        Ok(Some(format!(
            "To keep the daemon running when you are logged out, run: loginctl enable-linger {user}"
        )))
    }

    /// Where the daemon's log can be read.
    #[must_use]
    pub fn log_source(&self, spec_log_dir: &Path, lines: usize) -> LogSource {
        let count = lines.to_string();
        match self.kind {
            ServiceKind::Launchd => LogSource::Files(vec![
                spec_log_dir.join("kas.out.log"),
                spec_log_dir.join("kas.err.log"),
            ]),
            ServiceKind::SystemdUser => LogSource::Run(Cmd::new(
                "journalctl",
                &["--user", "-u", "kas", "-n", &count, "--no-pager"],
            )),
            ServiceKind::SystemdSystem => LogSource::Run(Cmd::new(
                "journalctl",
                &["-u", "kas", "-n", &count, "--no-pager"],
            )),
            // Task Scheduler keeps no output; the daemon writes this file (`--log-file`).
            ServiceKind::TaskScheduler => LogSource::Files(vec![spec_log_dir.join("kas.log")]),
        }
    }
}

/// The last `lines` lines of `text`.
#[must_use]
pub fn tail_lines(text: &str, lines: usize) -> String {
    let all: Vec<&str> = text.lines().collect();
    let start = all.len().saturating_sub(lines);
    all[start..].join("\n")
}
