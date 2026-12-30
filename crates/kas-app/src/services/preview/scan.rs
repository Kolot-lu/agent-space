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

/// Whether `item` belongs to a test run rather than to something an agent serves on purpose.
///
/// Best evidence first: the process descends from a running command of class test or e2e
/// (`test_pids`). Fallback for processes that left the tree: the program lives in cargo's
/// test output (`target/<profile>/deps/` or `target/<profile>/build/<pkg>/<hash>/out/`).
pub(super) fn is_test_run(item: &Observed, test_pids: &[u32]) -> bool {
    item.chain.iter().any(|pid| test_pids.contains(pid))
        || item
            .cmdline
            .first()
            .is_some_and(|program| in_cargo_test_output(program))
}

fn in_cargo_test_output(program: &str) -> bool {
    let parts: Vec<&str> = program.split(['/', '\\']).collect();
    let Some(target) = parts.iter().rposition(|part| *part == "target") else {
        return false;
    };
    // `target/<profile>/...`, or `target/<triple>/<profile>/...` when cross compiling.
    let below = &parts[target + 1..];
    let window = &below[..below.len().min(4)];
    window.contains(&"deps")
        || window
            .iter()
            .position(|part| *part == "build")
            .is_some_and(|build| below[build + 1..].contains(&"out"))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn item(chain: &[u32], program: &str) -> Observed {
        Observed {
            pid: chain[0],
            port: 4000,
            bind: BindScope::Loopback,
            cwd: None,
            cmdline: vec![program.to_owned(), "--exact".to_owned()],
            chain: chain.to_vec(),
        }
    }

    #[test]
    fn a_child_of_a_test_command_is_a_test_run() {
        assert!(is_test_run(&item(&[30, 20, 10], "/bin/anything"), &[10]));
        assert!(!is_test_run(&item(&[30, 20, 10], "/bin/anything"), &[11]));
        assert!(!is_test_run(&item(&[30, 20, 10], "/bin/anything"), &[]));
    }

    #[test]
    fn cargo_test_binaries_are_test_runs_by_path() {
        for program in [
            "/w/target/debug/deps/github_suite-0a1b2c",
            "/w/target/debug/build/kas-server-1f/out/it-9e8d",
            "/w/target/aarch64-apple-darwin/release/deps/it-1",
            "target/debug/deps/it-1",
            "C:\\w\\target\\debug\\deps\\it-1.exe",
        ] {
            assert!(is_test_run(&item(&[1], program), &[]), "{program}");
        }
    }

    #[test]
    fn real_servers_are_not_test_runs() {
        for program in [
            "node",
            "python3",
            "/w/target/debug/my-server",
            "/w/target/release/my-server",
            "/w/node_modules/.bin/vite",
            "/w/deps/server",
            "/w/target/debug/build/pkg-1f/build-script-build",
        ] {
            assert!(!is_test_run(&item(&[1], program), &[]), "{program}");
        }
    }
}
