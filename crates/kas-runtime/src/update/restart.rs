//! How the daemon restarts itself after a swap: through its service unit, or on its own.

use super::Os;
use crate::RuntimeError;
use std::convert::Infallible;
use std::ffi::OsString;
use std::path::PathBuf;

/// Exit code that asks a supervisor (systemd, Task Scheduler, launchd) to start us again.
pub const SUPERVISED_EXIT_CODE: i32 = 75;
/// Command-line flag every `kas service` unit passes to `kas serve`.
pub const SUPERVISED_FLAG: &str = "--supervised";
/// Environment variable with the same meaning (`1`), for hand-written units.
pub const SUPERVISED_ENV: &str = "KAS_SUPERVISED";

/// What the running process knows about how it was started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestartEnv {
    /// A service unit supervises this process (`--supervised` or `KAS_SUPERVISED=1`).
    pub supervised: bool,
    /// The (resolved) path of the binary to start again.
    pub exe: PathBuf,
    /// Arguments after the binary, as the process was started with.
    pub argv: Vec<OsString>,
}

impl RestartEnv {
    /// Builds the environment; `env_flag` is whether `KAS_SUPERVISED=1` is set.
    #[must_use]
    pub fn new(exe: PathBuf, argv: Vec<OsString>, env_flag: bool) -> Self {
        let supervised = env_flag || argv.iter().any(|arg| arg == SUPERVISED_FLAG);
        Self {
            supervised,
            exe,
            argv,
        }
    }

    /// Reads the supervision flag, the executable and the arguments of this process.
    ///
    /// # Errors
    /// Fails when the executable path is unknown.
    pub fn from_process() -> Result<Self, RuntimeError> {
        let exe = std::env::current_exe()
            .map_err(|source| RuntimeError::io("find the running executable", source))?;
        let argv: Vec<OsString> = std::env::args_os().skip(1).collect();
        let env = std::env::var_os(SUPERVISED_ENV).is_some_and(|value| value == "1");
        Ok(Self::new(exe, argv, env))
    }
}

/// The restart to carry out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestartPlan {
    /// Exit with [`SUPERVISED_EXIT_CODE`]; the supervisor starts the new binary.
    ExitSupervised,
    /// Replace this process by the new binary (unix, no supervisor).
    ExecSelf {
        /// Binary to run.
        exe: PathBuf,
        /// Arguments after the binary.
        argv: Vec<OsString>,
    },
    /// Start the new binary detached, then exit 0 (Windows, no supervisor).
    SpawnDetached {
        /// Binary to run.
        exe: PathBuf,
        /// Arguments after the binary.
        argv: Vec<OsString>,
    },
}

/// Chooses the restart: supervised → exit 75; else exec (unix) or detached spawn (Windows).
#[must_use]
pub fn restart_plan(env: &RestartEnv, os: Os) -> RestartPlan {
    if env.supervised {
        return RestartPlan::ExitSupervised;
    }
    let (exe, argv) = (env.exe.clone(), env.argv.clone());
    match os {
        Os::Unix => RestartPlan::ExecSelf { exe, argv },
        Os::Windows => RestartPlan::SpawnDetached { exe, argv },
    }
}

/// Carries the plan out. Returns only when the restart failed.
///
/// Call it after the graceful stop is complete: it does not return on success.
pub fn perform(plan: RestartPlan) -> Result<Infallible, RuntimeError> {
    match plan {
        RestartPlan::ExitSupervised => std::process::exit(SUPERVISED_EXIT_CODE),
        RestartPlan::ExecSelf { exe, argv } => exec_self(&exe, &argv),
        RestartPlan::SpawnDetached { exe, argv } => {
            spawn_detached(&exe, &argv)?;
            std::process::exit(0)
        }
    }
}

#[cfg(unix)]
fn exec_self(exe: &std::path::Path, argv: &[OsString]) -> Result<Infallible, RuntimeError> {
    use std::os::unix::process::CommandExt;
    let error = std::process::Command::new(exe).args(argv).exec();
    Err(RuntimeError::io("restart the daemon", error))
}

#[cfg(not(unix))]
fn exec_self(_exe: &std::path::Path, _argv: &[OsString]) -> Result<Infallible, RuntimeError> {
    Err(RuntimeError::message(
        "exec restart is not available on this OS",
    ))
}

fn spawn_detached(exe: &std::path::Path, argv: &[OsString]) -> Result<(), RuntimeError> {
    let mut command = std::process::Command::new(exe);
    command.args(argv);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP
        command.creation_flags(0x0000_0008 | 0x0000_0200);
    }
    command
        .spawn()
        .map(drop)
        .map_err(|source| RuntimeError::io("restart the daemon", source))
}
