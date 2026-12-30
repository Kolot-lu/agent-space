//! [`SessionService`]: idle timeouts, sleep after an approved task, low-memory sleep and the
//! live-session cap.

use super::decision::{Candidate, sleep_decision};
use crate::ports::{
    LiveCap, SessionPolicy, SessionSlotsView, SettingsRepo, SystemLoad, SystemMonitor,
};
use crate::services::notice_limit::NoticeLimit;
use crate::services::resources::{ResourceGovernor, auto_live_cap};
use crate::services::{AgentService, MailboxService, lock};
use crate::{AppEvent, AppResult, Deps, ProjectScope};
use kas_domain::{
    AgentId, AgentKind, AgentStatus, MessageKind, ProjectId, Recipient, Sender, Task, TaskStatus,
};
use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, Mutex};

/// Ports and services the session service drives.
pub struct SessionPorts {
    /// Shared app deps (repos, bus, clock).
    pub deps: Deps,
    /// Agents whose sessions are slept, woken and capped.
    pub agents: Arc<AgentService>,
    /// Mailbox for the low-memory note to coordinators.
    pub mailbox: Arc<MailboxService>,
    /// Where the policy is stored.
    pub settings: Arc<dyn SettingsRepo>,
    /// RAM sampler for the low-memory step.
    pub monitor: Arc<dyn SystemMonitor>,
    /// Device facts, profile and the memory-guard warn threshold.
    pub governor: Arc<ResourceGovernor>,
}

/// Puts idle agents to sleep and keeps the live-session cap in step with the policy.
pub struct SessionService {
    ports: SessionPorts,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    policy: SessionPolicy,
    /// Workers whose task was approved: they sleep after the grace once idle.
    task_done: HashSet<AgentId>,
    /// When each project last heard that agents were put to sleep for memory.
    memory_notices: NoticeLimit,
}

impl SessionService {
    /// Loads the stored policy (default when none) and applies its cap.
    ///
    /// # Errors
    /// Storage failures while loading the policy.
    pub async fn new(ports: SessionPorts) -> AppResult<Arc<Self>> {
        let policy = ports
            .settings
            .load_session_policy()
            .await?
            .unwrap_or_default();
        let service = Arc::new(Self {
            ports,
            state: Mutex::new(State {
                policy,
                ..State::default()
            }),
        });
        service.ports.agents.set_live_cap(service.live_cap());
        Ok(service)
    }

    pub(super) fn ports_bus(&self) -> Arc<dyn crate::EventBus> {
        Arc::clone(&self.ports.deps.bus)
    }

    /// Current policy.
    #[must_use]
    pub fn policy(&self) -> SessionPolicy {
        lock(&self.state).policy
    }

    /// Validates, stores and applies `policy`.
    ///
    /// # Errors
    /// [`crate::AppError::Validation`] for out-of-range values; storage failures.
    pub async fn set_policy(&self, policy: SessionPolicy) -> AppResult<SessionPolicy> {
        policy.validate()?;
        self.ports.settings.save_session_policy(&policy).await?;
        lock(&self.state).policy = policy;
        self.ports.agents.set_live_cap(self.live_cap());
        self.ports.agents.pump_queue().await;
        Ok(policy)
    }

    /// Effective live-session cap (Auto resolved for this device).
    #[must_use]
    pub fn live_cap(&self) -> u32 {
        match self.policy().live_cap {
            LiveCap::Manual { cap } => cap,
            LiveCap::Auto => self.auto_cap(),
        }
    }

    /// The cap Auto resolves to on this device.
    #[must_use]
    pub fn auto_cap(&self) -> u32 {
        let view = self.ports.governor.view();
        auto_live_cap(&view.facts, view.budget.profile)
    }

    /// Live sessions, cap, queue, asleep count, limit waits without a session and agents kept
    /// awake.
    ///
    /// # Errors
    /// Storage failures while loading agents.
    pub async fn slots_view(&self) -> AppResult<SessionSlotsView> {
        let (live, cap, queued) = self.ports.agents.slots_snapshot();
        let mut asleep_with_limit = Vec::new();
        let mut kept_awake = Vec::new();
        for (id, _) in self.ports.agents.idle_since() {
            let Some(agent) = self.ports.deps.agents.get(id).await? else {
                continue;
            };
            let live_session = self.ports.agents.has_live_session(id);
            if matches!(agent.status(), AgentStatus::WaitingLimit { .. }) && !live_session {
                asleep_with_limit.push(id);
            } else if live_session && self.ports.agents.kept_awake(id) {
                kept_awake.push(id);
            }
        }
        let mut asleep = 0u32;
        for project in self.ports.deps.projects.list().await? {
            let agents = self.ports.deps.agents.list_by_project(project.id()).await?;
            let count = agents
                .iter()
                .filter(|agent| matches!(agent.status(), AgentStatus::Asleep))
                .count();
            asleep = asleep.saturating_add(u32::try_from(count).unwrap_or(u32::MAX));
        }
        Ok(SessionSlotsView {
            live,
            cap,
            queued,
            asleep,
            asleep_with_limit,
            kept_awake,
        })
    }

    /// Reacts to an app event: an approved task marks its worker for sleep.
    pub async fn on_event(&self, event: &AppEvent) {
        if let AppEvent::TaskSaved { task } = event
            && matches!(task.status(), TaskStatus::Done)
            && let Some(assignee) = task.assignee()
            && self.only_done_work(assignee, task).await
        {
            lock(&self.state).task_done.insert(assignee);
        }
    }

    async fn only_done_work(&self, agent: AgentId, done: &Task) -> bool {
        let Ok(Some(row)) = self.ports.deps.agents.get(agent).await else {
            return false;
        };
        if row.kind() != AgentKind::Worker {
            return false;
        }
        !self.has_active_task(agent, done.project_id()).await
    }

    async fn has_active_task(&self, agent: AgentId, project: ProjectId) -> bool {
        let Ok(tasks) = self.ports.deps.tasks.list_by_project(project).await else {
            return true;
        };
        tasks.iter().any(|task| {
            task.assignee() == Some(agent)
                && matches!(
                    task.status(),
                    TaskStatus::Todo | TaskStatus::InProgress | TaskStatus::Review
                )
        })
    }

    /// One pass: sleep idle agents per the policy and free memory, then start queued agents.
    pub async fn tick(&self) {
        self.ports.agents.set_live_cap(self.live_cap());
        let now = self.ports.deps.clock.now();
        let low = self.low_memory(&self.ports.monitor.sample());
        let candidates = self.candidates().await;
        let policy = self.policy();
        let mut slept = Vec::new();
        for (id, reason) in sleep_decision(&policy, &candidates, low, now) {
            match self.ports.agents.sleep_if_idle(id, reason).await {
                Ok(true) => {
                    lock(&self.state).task_done.remove(&id);
                    slept.push(id);
                }
                Ok(false) => {}
                Err(err) => tracing::warn!(agent_id = %id, %err, "could not put agent to sleep"),
            }
        }
        if let Some(used) = low {
            self.note_low_memory(&slept, used).await;
        }
        self.ports.agents.pump_queue().await;
    }

    /// RAM used percent when at or above the memory-guard warn threshold.
    fn low_memory(&self, load: &SystemLoad) -> Option<u8> {
        let warn_at = 100u8.saturating_sub(self.ports.governor.limits().min_ram_available_percent);
        let used = 100u8.saturating_sub(load.available_ram_percent());
        (used >= warn_at).then_some(used)
    }

    async fn candidates(&self) -> Vec<Candidate> {
        let mut out = Vec::new();
        for (id, idle_since) in self.ports.agents.idle_since() {
            let Ok(Some(agent)) = self.ports.deps.agents.get(id).await else {
                continue;
            };
            let limit = matches!(agent.status(), AgentStatus::WaitingLimit { .. });
            if limit && !self.ports.agents.has_live_session(id) {
                continue;
            }
            let mut task_done = lock(&self.state).task_done.contains(&id);
            if task_done && self.has_active_task(id, agent.project_id()).await {
                lock(&self.state).task_done.remove(&id);
                task_done = false;
            }
            out.push(Candidate {
                agent: id,
                kind: agent.kind(),
                limit,
                idle_since,
                kept_awake: self.ports.agents.kept_awake(id),
                task_done,
            });
        }
        out
    }

    /// A note to the awake coordinator of each project that lost agents, at most once per
    /// quarter hour for a project.
    async fn note_low_memory(&self, slept: &[AgentId], used: u8) {
        if slept.is_empty() {
            return;
        }
        let mut per_project: BTreeMap<ProjectId, usize> = BTreeMap::new();
        for id in slept {
            if let Ok(Some(agent)) = self.ports.deps.agents.get(*id).await {
                *per_project.entry(agent.project_id()).or_default() += 1;
            }
        }
        let now = self.ports.deps.clock.now();
        for (project, count) in per_project {
            if lock(&self.state)
                .memory_notices
                .allow_memory_notice(project, now)
            {
                self.note_coordinator(project, count, used).await;
            }
        }
    }

    async fn note_coordinator(&self, project: ProjectId, count: usize, used: u8) {
        let Ok(agents) = self.ports.deps.agents.list_by_project(project).await else {
            return;
        };
        let Some(coordinator) = agents.iter().find(|agent| {
            agent.kind() == AgentKind::Coordinator
                && !matches!(agent.status(), AgentStatus::Asleep)
                && !agent.status().is_terminal()
        }) else {
            return;
        };
        let body = format!("Memory at {used} %: {count} idle agents went to sleep.");
        if let Err(err) = self
            .ports
            .mailbox
            .send(
                ProjectScope::Project(project),
                project,
                Sender::System,
                Recipient::Agent {
                    id: coordinator.id(),
                },
                MessageKind::Note,
                "Memory".to_owned(),
                body,
                None,
            )
            .await
        {
            tracing::warn!(%project, %err, "low-memory note failed");
        }
    }
}
