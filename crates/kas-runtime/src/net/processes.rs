//! [`ProcessInfo`] over a `sysinfo` snapshot.

use kas_app::ProcessInfo;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// One refreshed snapshot of parents; working directories and argument lists are read only for
/// the pids asked about, since reading them for every process is the expensive part.
pub struct SysinfoProcessInfo {
    /// `None` when `sysinfo` failed to initialise; every query then answers "unknown".
    state: Mutex<Option<Snapshot>>,
}

struct Snapshot {
    system: System,
    /// Pids whose cwd and arguments were read since the last [`ProcessInfo::refresh`].
    detailed: HashSet<u32>,
}

impl SysinfoProcessInfo {
    /// Builds the adapter; call [`ProcessInfo::refresh`] before querying.
    #[must_use]
    pub fn new() -> Self {
        let state = System::new().ok().map(|system| Snapshot {
            system,
            detailed: HashSet::new(),
        });
        Self {
            state: Mutex::new(state),
        }
    }

    fn with<T>(&self, read: impl FnOnce(&mut Snapshot) -> T) -> Option<T> {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.as_mut().map(read)
    }

    /// Reads `pid`'s cwd and arguments once per snapshot, then returns what `read` takes.
    fn detailed<T>(&self, pid: u32, read: impl FnOnce(&sysinfo::Process) -> T) -> Option<T> {
        self.with(|snapshot| {
            let id = Pid::from_u32(pid);
            if snapshot.detailed.insert(pid) {
                snapshot.system.refresh_processes_specifics(
                    ProcessesToUpdate::Some(&[id]),
                    false,
                    ProcessRefreshKind::nothing()
                        .with_cwd(UpdateKind::Always)
                        .with_cmd(UpdateKind::Always),
                );
            }
            snapshot.system.process(id).map(read)
        })
        .flatten()
    }
}

impl Default for SysinfoProcessInfo {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessInfo for SysinfoProcessInfo {
    fn refresh(&self) {
        self.with(|snapshot| {
            snapshot.detailed.clear();
            snapshot.system.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing(),
            );
        });
    }

    fn parents(&self) -> HashMap<u32, u32> {
        self.with(|snapshot| {
            snapshot
                .system
                .processes()
                .iter()
                .filter_map(|(pid, process)| {
                    process
                        .parent()
                        .map(|parent| (pid.as_u32(), parent.as_u32()))
                })
                .collect()
        })
        .unwrap_or_default()
    }

    fn cwd(&self, pid: u32) -> Option<PathBuf> {
        self.detailed(pid, |process| {
            process.cwd().map(std::path::Path::to_path_buf)
        })
        .flatten()
    }

    fn cmdline(&self, pid: u32) -> Vec<String> {
        self.detailed(pid, |process| {
            process
                .cmd()
                .iter()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
    }
}
