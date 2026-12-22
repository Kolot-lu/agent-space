//! [`ProcessInfo`] over a `sysinfo` snapshot.

use kas_app::ProcessInfo;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// One refreshed snapshot of parents, working directories and argument lists.
pub struct SysinfoProcessInfo {
    /// `None` when `sysinfo` failed to initialise; every query then answers "unknown".
    system: Mutex<Option<System>>,
}

impl SysinfoProcessInfo {
    /// Builds the adapter; call [`ProcessInfo::refresh`] before querying.
    #[must_use]
    pub fn new() -> Self {
        Self {
            system: Mutex::new(System::new().ok()),
        }
    }

    fn with<T>(&self, read: impl FnOnce(&System) -> T) -> Option<T> {
        let guard = self
            .system
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.as_ref().map(read)
    }
}

impl Default for SysinfoProcessInfo {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessInfo for SysinfoProcessInfo {
    fn refresh(&self) {
        let mut guard = self
            .system
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(system) = guard.as_mut() {
            system.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing()
                    .with_cwd(UpdateKind::Always)
                    .with_cmd(UpdateKind::Always),
            );
        }
    }

    fn parents(&self) -> HashMap<u32, u32> {
        self.with(|system| {
            system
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
        self.with(|system| {
            system
                .process(Pid::from_u32(pid))
                .and_then(|process| process.cwd().map(std::path::Path::to_path_buf))
        })
        .flatten()
    }

    fn cmdline(&self, pid: u32) -> Vec<String> {
        self.with(|system| {
            system
                .process(Pid::from_u32(pid))
                .map_or_else(Vec::new, |process| {
                    process
                        .cmd()
                        .iter()
                        .map(|arg| arg.to_string_lossy().into_owned())
                        .collect()
                })
        })
        .unwrap_or_default()
    }
}
