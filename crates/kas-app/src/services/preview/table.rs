//! Known servers: diff by `(agent, pid, port)` and stopped retention.

use super::scan::Observed;
use super::types::{PreviewServer, ServerState};
use kas_domain::{AgentId, ServerKind, label_server};
use std::collections::{HashMap, HashSet};
use time::OffsetDateTime;

/// How long a stopped server stays listed.
pub(super) const STOPPED_RETENTION: time::Duration = time::Duration::minutes(10);
/// Stopped servers kept per agent; the most recently seen ones win.
pub(super) const STOPPED_KEPT: usize = 5;

type Key = (AgentId, u32, u16);

/// One observed server together with the agents that own it.
pub(super) struct Seen {
    pub(super) item: Observed,
    pub(super) owners: Vec<AgentId>,
}

#[derive(Default)]
pub(super) struct Table {
    entries: HashMap<Key, PreviewServer>,
}

impl Table {
    /// Servers of `agent`: running ones by port then pid, then stopped ones, newest first.
    pub(super) fn for_agent(&self, agent: AgentId) -> Vec<PreviewServer> {
        let mut list: Vec<PreviewServer> = self
            .entries
            .values()
            .filter(|server| server.agent == agent)
            .cloned()
            .collect();
        list.sort_by_key(|server| {
            (
                server.state == ServerState::Stopped,
                std::cmp::Reverse(stopped_age(server)),
                server.port,
                server.pid,
            )
        });
        list
    }

    /// Agents that have at least one server.
    pub(super) fn agents(&self) -> std::collections::HashSet<AgentId> {
        self.entries.values().map(|server| server.agent).collect()
    }

    /// Whether some agent has a live, non-database server on `port`.
    pub(super) fn serves(&self, port: u16) -> bool {
        self.entries.values().any(|server| {
            server.port == port
                && server.state == ServerState::Up
                && server.kind != ServerKind::Database
        })
    }

    /// Applies one scan and returns the agents whose list changed (not counting `last_seen`).
    pub(super) fn apply(&mut self, seen: &[Seen], now: OffsetDateTime) -> Vec<AgentId> {
        let mut changed = HashSet::new();
        let mut live: HashSet<Key> = HashSet::new();
        for entry in seen {
            let shared = entry.owners.len() > 1;
            for &agent in &entry.owners {
                let key = (agent, entry.item.pid, entry.item.port);
                live.insert(key);
                if self.upsert(key, &entry.item, shared, now) {
                    changed.insert(agent);
                }
            }
        }
        for (key, server) in &mut self.entries {
            if !live.contains(key) && server.state == ServerState::Up {
                server.state = ServerState::Stopped;
                changed.insert(server.agent);
            }
        }
        self.entries.retain(|_, server| {
            let keep = server.state == ServerState::Up || !expired(server, now);
            if !keep {
                changed.insert(server.agent);
            }
            keep
        });
        self.trim_stopped(&mut changed);
        let mut list: Vec<AgentId> = changed.into_iter().collect();
        list.sort();
        list
    }

    /// Drops the oldest stopped servers of each agent beyond [`STOPPED_KEPT`].
    fn trim_stopped(&mut self, changed: &mut HashSet<AgentId>) {
        let mut stopped: Vec<(AgentId, OffsetDateTime, Key)> = self
            .entries
            .iter()
            .filter(|(_, server)| server.state == ServerState::Stopped)
            .map(|(key, server)| (server.agent, server.last_seen, *key))
            .collect();
        // Newest first; the key breaks ties so the choice is stable.
        stopped.sort_by(|a, b| b.1.cmp(&a.1).then(a.2.cmp(&b.2)));
        let mut kept: HashMap<AgentId, usize> = HashMap::new();
        for (agent, _, key) in stopped {
            let count = kept.entry(agent).or_insert(0);
            *count += 1;
            if *count > STOPPED_KEPT {
                self.entries.remove(&key);
                changed.insert(agent);
            }
        }
    }

    fn upsert(&mut self, key: Key, item: &Observed, shared: bool, now: OffsetDateTime) -> bool {
        let (kind, label) = label_server(&item.cmdline, item.port);
        let fresh = PreviewServer {
            agent: key.0,
            port: item.port,
            bind: item.bind,
            kind,
            label,
            command: item.command(),
            pid: item.pid,
            state: ServerState::Up,
            shared,
            since: now,
            last_seen: now,
        };
        match self.entries.get_mut(&key) {
            None => {
                self.entries.insert(key, fresh);
                true
            }
            Some(old) => {
                let revived = old.state == ServerState::Stopped;
                let differs = revived || !same(old, &fresh);
                let since = if revived { now } else { old.since };
                *old = PreviewServer { since, ..fresh };
                differs
            }
        }
    }
}

fn same(old: &PreviewServer, fresh: &PreviewServer) -> bool {
    old.bind == fresh.bind
        && old.kind == fresh.kind
        && old.label == fresh.label
        && old.command == fresh.command
        && old.shared == fresh.shared
}

/// Last-seen time of a stopped server; running ones all rank alike.
fn stopped_age(server: &PreviewServer) -> OffsetDateTime {
    if server.state == ServerState::Stopped {
        server.last_seen
    } else {
        OffsetDateTime::UNIX_EPOCH
    }
}

fn expired(server: &PreviewServer, now: OffsetDateTime) -> bool {
    now - server.last_seen >= STOPPED_RETENTION
}
