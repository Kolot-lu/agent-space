//! One scan: blocking observation of sockets and processes, then ownership by agent.

use super::service::Exclusions;
use crate::AppResult;
use crate::ports::{AgentRoot, ListeningPorts, ProcessInfo};
use kas_domain::{AgentId, BindScope};
use std::collections::HashMap;
use std::path::PathBuf;

const MAX_DEPTH: usize = 64;
const COMMAND_ARGS: usize = 3;

/// A listening socket with what the process snapshot knows about its owner.
#[derive(Debug, Clone)]
pub(super) struct Observed {
    pub(super) pid: u32,
    pub(super) port: u16,
    pub(super) bind: BindScope,
    pub(super) cwd: Option<PathBuf>,
    pub(super) cmdline: Vec<String>,
    /// `pid` and its ancestors, nearest first.
    pub(super) chain: Vec<u32>,
}

impl Observed {
    pub(super) fn command(&self) -> String {
        let end = self.cmdline.len().min(COMMAND_ARGS);
        self.cmdline[..end].join(" ")
    }
}

/// Lists sockets and, when any is left after the exclusions, refreshes the process table once
/// (blocking).
pub(super) fn observe(
    listening: &dyn ListeningPorts,
    procs: &dyn ProcessInfo,
    exclusions: &Exclusions,
) -> AppResult<Vec<Observed>> {
    let sockets: Vec<_> = listening
        .listening()?
        .into_iter()
        .filter(|socket| !exclusions.excludes(socket.pid, socket.port))
        .collect();
    if sockets.is_empty() {
        // Nothing to attribute: skip the process table, the costly half of a scan.
        return Ok(Vec::new());
    }
    procs.refresh();
    let parents = procs.parents();
    let mut seen: HashMap<(u32, u16), Observed> = HashMap::new();
    for socket in sockets {
        seen.entry((socket.pid, socket.port))
            .and_modify(|item| {
                if socket.bind == BindScope::Any {
                    item.bind = BindScope::Any;
                }
            })
            .or_insert_with(|| Observed {
                pid: socket.pid,
                port: socket.port,
                bind: socket.bind,
                cwd: procs.cwd(socket.pid),
                cmdline: procs.cmdline(socket.pid),
                chain: ancestors(socket.pid, &parents),
            });
    }
    Ok(seen.into_values().collect())
}

fn ancestors(pid: u32, parents: &HashMap<u32, u32>) -> Vec<u32> {
    let mut chain = vec![pid];
    let mut current = pid;
    while let Some(&parent) = parents.get(&current) {
        if parent == 0 || chain.contains(&parent) || chain.len() >= MAX_DEPTH {
            break;
        }
        chain.push(parent);
        current = parent;
    }
    chain
}

/// Agents that own `item`: a root pid is an ancestor, or the cwd is inside a root directory.
pub(super) fn owners(item: &Observed, roots: &[AgentRoot]) -> Vec<AgentId> {
    roots
        .iter()
        .filter(|root| {
            root.pids.iter().any(|pid| item.chain.contains(pid))
                || item
                    .cwd
                    .as_ref()
                    .is_some_and(|cwd| root.dirs.iter().any(|dir| cwd.starts_with(dir)))
        })
        .map(|root| root.agent)
        .collect()
}
