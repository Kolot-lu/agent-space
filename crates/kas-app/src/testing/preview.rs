//! Scripted fakes for the Preview ports.

use crate::AppResult;
use crate::ports::{AgentRoot, AgentRoots, ListeningPorts, ListeningSocket, ProcessInfo};
use crate::testing::util::lock;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

/// Listening sockets set by the test.
#[derive(Default)]
pub struct FakeListening {
    sockets: Mutex<Vec<ListeningSocket>>,
}

impl FakeListening {
    /// Replaces the listing.
    pub fn set(&self, sockets: Vec<ListeningSocket>) {
        *lock(&self.sockets) = sockets;
    }
}

impl ListeningPorts for FakeListening {
    fn listening(&self) -> AppResult<Vec<ListeningSocket>> {
        Ok(lock(&self.sockets).clone())
    }
}

#[derive(Default)]
struct Table {
    parents: HashMap<u32, u32>,
    cwds: HashMap<u32, PathBuf>,
    cmdlines: HashMap<u32, Vec<String>>,
}

/// A process table set by the test.
#[derive(Default)]
pub struct FakeProcesses {
    table: Mutex<Table>,
}

impl FakeProcesses {
    /// Adds or replaces a process.
    pub fn set(&self, pid: u32, parent: u32, cwd: Option<&str>, argv: &[&str]) {
        let mut table = lock(&self.table);
        table.parents.insert(pid, parent);
        match cwd {
            Some(dir) => table.cwds.insert(pid, PathBuf::from(dir)),
            None => table.cwds.remove(&pid),
        };
        table
            .cmdlines
            .insert(pid, argv.iter().map(|arg| (*arg).to_owned()).collect());
    }
}

impl ProcessInfo for FakeProcesses {
    fn refresh(&self) {}

    fn parents(&self) -> HashMap<u32, u32> {
        lock(&self.table).parents.clone()
    }

    fn cwd(&self, pid: u32) -> Option<PathBuf> {
        lock(&self.table).cwds.get(&pid).cloned()
    }

    fn cmdline(&self, pid: u32) -> Vec<String> {
        lock(&self.table)
            .cmdlines
            .get(&pid)
            .cloned()
            .unwrap_or_default()
    }
}

/// Agent roots set by the test.
#[derive(Default)]
pub struct FakeAgentRoots {
    roots: Mutex<Vec<AgentRoot>>,
}

impl FakeAgentRoots {
    /// Replaces the roots.
    pub fn set(&self, roots: Vec<AgentRoot>) {
        *lock(&self.roots) = roots;
    }
}

#[async_trait::async_trait]
impl AgentRoots for FakeAgentRoots {
    async fn roots(&self) -> AppResult<Vec<AgentRoot>> {
        Ok(lock(&self.roots).clone())
    }
}
