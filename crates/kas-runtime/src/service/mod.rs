//! Running the daemon as an OS service: unit rendering and a service manager per platform.
//!
//! Rendering is pure text. The manager builds a list of [`Step`]s (write a file, run a command)
//! and runs them through an injected [`CommandExec`], so tests check argv without touching the OS.

mod exec;
mod manager;
mod render;
mod steps;

#[cfg(test)]
mod manager_tests;
#[cfg(test)]
mod render_tests;

use crate::RuntimeError;
use std::path::{Path, PathBuf};

pub use exec::{Cmd, CommandExec, ExecOutput, Step, SystemExec};
pub use manager::{LogSource, ServiceManager, ServiceState, tail_lines};

/// launchd label, also the plist file stem.
pub const LAUNCHD_LABEL: &str = "lu.kolot.kas.daemon";
/// systemd unit name.
pub const SYSTEMD_UNIT: &str = "kas.service";
/// Task Scheduler task name.
pub const TASK_NAME: &str = "KAS daemon";

/// `base` + `/` + `rest`, always with `/`, whatever the host separator is.
///
/// launchd and systemd files describe a unix machine, so their paths must not take the host's
/// separator (`PathBuf::join` would put `\\` there on a Windows host, e.g. for a dry run).
pub(crate) fn unix_join(base: &Path, rest: &str) -> PathBuf {
    let base = base.to_string_lossy();
    PathBuf::from(format!("{}/{rest}", base.trim_end_matches(['/', '\\'])))
}

/// What the service runs and where it keeps its files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceSpec {
    /// Absolute path of the `kas` binary.
    pub exe: PathBuf,
    /// Arguments after the binary (`serve --bind …`).
    pub args: Vec<String>,
    /// Daemon data directory.
    pub data_dir: PathBuf,
    /// Directory for the log files (launchd stdout / stderr, the Windows `--log-file`).
    pub log_dir: PathBuf,
    /// Environment variables the service runs with (only `PATH`; none on Windows).
    pub env: Vec<(String, String)>,
}

/// The service format of the current OS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceKind {
    /// macOS launchd user agent.
    Launchd,
    /// systemd user unit (Linux default).
    SystemdUser,
    /// systemd system unit (`--system`, needs root).
    SystemdSystem,
    /// Windows Task Scheduler task at logon.
    TaskScheduler,
}

impl ServiceKind {
    /// The kind for the OS this binary runs on.
    ///
    /// # Errors
    /// Fails on an unsupported OS, or when `system` is asked for outside Linux.
    pub fn host(system: bool) -> Result<Self, RuntimeError> {
        if system && !cfg!(target_os = "linux") {
            return Err(RuntimeError::message("--system is only available on Linux"));
        }
        if cfg!(target_os = "macos") {
            Ok(Self::Launchd)
        } else if cfg!(target_os = "linux") {
            Ok(if system {
                Self::SystemdSystem
            } else {
                Self::SystemdUser
            })
        } else if cfg!(windows) {
            Ok(Self::TaskScheduler)
        } else {
            Err(RuntimeError::message(
                "services are not supported on this OS",
            ))
        }
    }

    /// Where the unit (or task definition) file lives.
    #[must_use]
    pub fn unit_path(self, env: &ServiceEnv, data_dir: &Path) -> PathBuf {
        match self {
            Self::Launchd => unix_join(
                &env.home,
                &format!("Library/LaunchAgents/{LAUNCHD_LABEL}.plist"),
            ),
            Self::SystemdUser => {
                unix_join(&env.config_home, &format!("systemd/user/{SYSTEMD_UNIT}"))
            }
            Self::SystemdSystem => PathBuf::from(format!("/etc/systemd/system/{SYSTEMD_UNIT}")),
            Self::TaskScheduler => data_dir.join("kas-task.xml"),
        }
    }

    /// Renders the unit text. `run_user` is only used by the systemd system unit.
    #[must_use]
    pub fn render(self, spec: &ServiceSpec, run_user: &str) -> String {
        match self {
            Self::Launchd => render::plist(spec),
            Self::SystemdUser => render::systemd(spec, None),
            Self::SystemdSystem => render::systemd(spec, Some(run_user)),
            Self::TaskScheduler => render::task_xml(spec),
        }
    }

    /// File bytes for the unit text (Task Scheduler wants UTF-16 with a byte-order mark).
    #[must_use]
    pub fn encode(self, text: &str) -> Vec<u8> {
        if self == Self::TaskScheduler {
            let mut bytes = vec![0xFF, 0xFE];
            bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
            bytes
        } else {
            text.as_bytes().to_vec()
        }
    }
}

/// The current user and the folders unit files go into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceEnv {
    /// Home directory.
    pub home: PathBuf,
    /// User config directory (`$XDG_CONFIG_HOME` or `~/.config` on Linux).
    pub config_home: PathBuf,
    /// Login name (systemd `User=`, linger).
    pub user: String,
    /// Numeric user id (launchd `gui/<uid>`); `None` where there is none.
    pub uid: Option<u32>,
}
