//! [`PreviewService`]: scan cadence, watch set, running commands and change events.

use super::scan::{Observed, is_test_run, observe, owners};
use super::screenshots::ScreenshotPorts;
use super::table::{Seen, Table};
use super::types::PreviewServer;
use crate::ports::{AgentRoot, AgentRoots, ListeningPorts, ProcessInfo};
use crate::services::lock;
use crate::services::lookup::not_found;
use crate::{AppError, AppEvent, AppResult, Deps, ProjectScope};
use kas_domain::{AgentId, CommandClass, CommandId, CommandStatus};
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tokio::sync::Notify;

/// Scan period while a client watches an agent or a command runs.
pub const WATCHED_INTERVAL: Duration = Duration::from_secs(3);
/// Scan period otherwise.
pub const IDLE_INTERVAL: Duration = Duration::from_secs(15);
const DAEMON_PORTS: [u16; 2] = [7420, 7430];
const PRIVILEGED_BELOW: u16 = 1024;

/// Sockets that are never listed.
#[derive(Debug, Clone, Default)]
pub struct Exclusions {
    own_pid: Option<u32>,
    ports: HashSet<u16>,
}

impl Exclusions {
    /// Excludes ports below 1024, 7420, 7430, `extra` ports (the daemon's own sockets) and every
    /// socket of `own_pid`.
    #[must_use]
    pub fn new(own_pid: Option<u32>, extra: impl IntoIterator<Item = u16>) -> Self {
        let mut ports: HashSet<u16> = DAEMON_PORTS.into_iter().collect();
        ports.extend(extra);
        Self { own_pid, ports }
    }

    pub(super) fn excludes(&self, pid: u32, port: u16) -> bool {
        self.reserves(port) || self.own_pid == Some(pid)
    }

    /// Ports no agent server may use: privileged ones and the daemon's own.
    pub(super) fn reserves(&self, port: u16) -> bool {
        port < PRIVILEGED_BELOW || self.ports.contains(&port)
    }
}

/// The OS-facing ports the service scans with.
#[derive(Clone)]
pub struct PreviewPorts {
    /// Listening TCP sockets.
    pub listening: Arc<dyn ListeningPorts>,
    /// Process table snapshot.
    pub procs: Arc<dyn ProcessInfo>,
    /// Agents to match against.
    pub roots: Arc<dyn AgentRoots>,
}

/// A running command the scan knows about.
struct RunningCommand {
    /// Owner and pid, when known.
    owner: Option<(AgentId, u32)>,
    /// A test or e2e run: the sockets of its tree are test fixtures, not servers.
    test_pid: Option<u32>,
}

#[derive(Default)]
struct Running {
    commands: HashMap<CommandId, RunningCommand>,
}

/// Detects the servers agents started and tells the UI when the set changes.
pub struct PreviewService {
    pub(super) deps: Deps,
    ports: PreviewPorts,
    pub(super) exclusions: Exclusions,
    pub(super) table: Mutex<Table>,
    running: Mutex<Running>,
    watches: Mutex<HashSet<(u64, AgentId)>>,
    scanning: AtomicBool,
    wake: Notify,
    pub(super) screenshots: OnceLock<ScreenshotPorts>,
}

impl PreviewService {
    /// Builds a service; start [`Self::run`] to scan on a schedule.
    #[must_use]
    pub fn new(deps: Deps, ports: PreviewPorts, exclusions: Exclusions) -> Arc<Self> {
        Arc::new(Self {
            deps,
            ports,
            exclusions,
            table: Mutex::new(Table::default()),
            running: Mutex::new(Running::default()),
            watches: Mutex::new(HashSet::new()),
            scanning: AtomicBool::new(false),
            wake: Notify::new(),
            screenshots: OnceLock::new(),
        })
    }

    /// Servers of `agent` after a fresh scan, ordered by port.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for an unknown agent or one outside `scope`, or storage and scan
    /// failures.
    pub async fn list(&self, scope: ProjectScope, agent: AgentId) -> AppResult<Vec<PreviewServer>> {
        let found = not_found(
            "agent",
            agent.to_string(),
            self.deps.agents.get(agent).await?,
        )?;
        scope.check(found)?;
        self.scan().await?;
        Ok(lock(&self.table).for_agent(agent))
    }

    /// Agents with a server in the last scan (no new scan).
    #[must_use]
    pub fn serving_agents(&self) -> std::collections::HashSet<AgentId> {
        lock(&self.table).agents()
    }

    /// Starts or stops one client's watch of an agent's preview and rescans on start.
    pub fn watch(&self, client: u64, agent: AgentId, on: bool) {
        let changed = {
            let mut watches = lock(&self.watches);
            if on {
                watches.insert((client, agent))
            } else {
                watches.remove(&(client, agent))
            }
        };
        if on && changed {
            self.wake.notify_one();
        }
    }

    /// Drops every watch of a disconnected client.
    pub fn drop_client(&self, client: u64) {
        lock(&self.watches).retain(|(owner, _)| *owner != client);
    }

    /// Time until the next scheduled scan: 3 s while watched or a command runs, else 15 s.
    #[must_use]
    pub fn interval(&self) -> Duration {
        if lock(&self.watches).is_empty() && lock(&self.running).commands.is_empty() {
            IDLE_INTERVAL
        } else {
            WATCHED_INTERVAL
        }
    }

    /// Scans once and publishes a change per agent whose list changed.
    ///
    /// Returns `false` without scanning when the previous scan is still running.
    ///
    /// # Errors
    /// Storage failures reading agents, or the OS refusing the socket listing.
    pub async fn scan(&self) -> AppResult<bool> {
        if self.scanning.swap(true, Ordering::AcqRel) {
            return Ok(false);
        }
        let outcome = self.scan_once().await;
        self.scanning.store(false, Ordering::Release);
        outcome.map(|()| true)
    }

    /// Scans on a schedule until `stop` completes; rescans when a command starts.
    pub async fn run(self: Arc<Self>, stop: impl Future<Output = ()> + Send) {
        let mut events = Some(self.deps.bus.subscribe());
        tokio::pin!(stop);
        let mut next = tokio::time::Instant::now();
        loop {
            let due = tokio::select! {
                () = &mut stop => return,
                () = tokio::time::sleep_until(next) => true,
                () = self.wake.notified() => true,
                event = next_event(&mut events) => self.handle_bus(event, &mut events),
            };
            if due {
                if let Err(err) = self.scan().await {
                    tracing::warn!("preview scan failed: {err}");
                }
                next = tokio::time::Instant::now() + self.interval();
            }
        }
    }

    fn handle_bus(
        &self,
        event: Option<AppEvent>,
        events: &mut Option<Box<dyn crate::EventStream>>,
    ) -> bool {
        if let Some(event) = event {
            return self.on_event(&event);
        }
        *events = None;
        false
    }

    /// Tracks running commands from bus events; returns `true` when a command just started.
    pub fn on_event(&self, event: &AppEvent) -> bool {
        let AppEvent::CommandSaved { run } = event else {
            return false;
        };
        let mut running = lock(&self.running);
        match run.status() {
            CommandStatus::Running { pid } => {
                let command = RunningCommand {
                    owner: run.agent().zip(*pid),
                    test_pid: pid
                        .filter(|_| matches!(run.class(), CommandClass::Test | CommandClass::E2e)),
                };
                running.commands.insert(run.id(), command).is_none()
            }
            CommandStatus::Queued { .. } => false,
            _ => {
                running.commands.remove(&run.id());
                false
            }
        }
    }

    async fn scan_once(&self) -> AppResult<()> {
        let mut roots = self.ports.roots.roots().await?;
        self.add_command_pids(&mut roots);
        let test_pids = self.test_pids();
        let observed = self.observe().await?;
        let seen: Vec<Seen> = observed
            .into_iter()
            .filter(|item| !is_test_run(item, &test_pids))
            .map(|item| Seen {
                owners: owners(&item, &roots),
                item,
            })
            .filter(|seen| !seen.owners.is_empty())
            .collect();
        let now = self.deps.clock.now();
        let lists: Vec<(AgentId, Vec<PreviewServer>)> = {
            let mut table = lock(&self.table);
            let changed = table.apply(&seen, now);
            changed
                .into_iter()
                .map(|agent| (agent, table.for_agent(agent)))
                .collect()
        };
        for (agent, servers) in lists {
            self.deps
                .bus
                .publish(AppEvent::PreviewServersChanged { agent, servers });
        }
        Ok(())
    }

    fn add_command_pids(&self, roots: &mut [AgentRoot]) {
        let running = lock(&self.running);
        for (agent, pid) in running
            .commands
            .values()
            .filter_map(|command| command.owner)
        {
            if let Some(root) = roots.iter_mut().find(|root| root.agent == agent) {
                root.pids.push(pid);
            }
        }
    }

    fn test_pids(&self) -> Vec<u32> {
        let running = lock(&self.running);
        running
            .commands
            .values()
            .filter_map(|command| command.test_pid)
            .collect()
    }

    async fn observe(&self) -> AppResult<Vec<Observed>> {
        let listening = Arc::clone(&self.ports.listening);
        let procs = Arc::clone(&self.ports.procs);
        let exclusions = self.exclusions.clone();
        tokio::task::spawn_blocking(move || {
            observe(listening.as_ref(), procs.as_ref(), &exclusions)
        })
        .await
        .map_err(|err| AppError::Runtime(format!("preview scan task: {err}")))?
    }
}

/// Next bus event; waits forever once the stream is gone (the timer keeps the loop alive).
async fn next_event(events: &mut Option<Box<dyn crate::EventStream>>) -> Option<AppEvent> {
    match events {
        Some(stream) => stream.next().await,
        None => std::future::pending().await,
    }
}

impl crate::ports::ServingAgents for PreviewService {
    fn serving_agents(&self) -> std::collections::HashSet<AgentId> {
        PreviewService::serving_agents(self)
    }
}
