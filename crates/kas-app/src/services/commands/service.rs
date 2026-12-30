//! [`CommandService`]: heavy queue, output, progress, kill and notify.

use super::cwd::resolve_cwd;
use super::guard::guard_decision;
use super::lane::{close_overrun, next_light};
use super::log_tap::DigestTap;
use super::notify::{deliver_kill_notify, deliver_result_notify};
use super::queue::{next_admitted, publish_load, requeue_waiting};
use super::service_helpers::{
    load_run_agent, projects_with_running_heavy, sample_rss_outside_lock,
};
use super::start_process::start_process;
use super::state::State;
use super::types::{CommandDeps, RunCommandRequest};
use crate::services::resources::ResourceGovernor;
use crate::{AppError, AppEvent, AppResult, ProjectScope};
use kas_domain::{
    AgentKind, CommandId, CommandOrigin, CommandRun, CommandStatus, Killer, ProjectId,
    classify_command,
};
use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;

/// Per-device command queue: admit heavy runs, stream output, kill and notify.
pub struct CommandService {
    pub(super) deps: CommandDeps,
    pub(super) governor: Arc<ResourceGovernor>,
    state: Mutex<State>,
    /// Serializes journal writes.
    pub(super) journal_order: tokio::sync::Mutex<()>,
    self_weak: Weak<Self>,
    pub(super) redaction: Mutex<Option<Arc<crate::services::secrets::SecretRedaction>>>,
}

impl CommandService {
    /// Creates a shared service with the given ports and resource governor.
    #[must_use]
    pub fn new(deps: CommandDeps, governor: Arc<ResourceGovernor>) -> Arc<Self> {
        let limits = governor.limits();
        let service = Arc::new_cyclic(|weak| Self {
            deps,
            governor,
            state: Mutex::new(State::new(limits)),
            journal_order: tokio::sync::Mutex::new(()),
            self_weak: weak.clone(),
            redaction: Mutex::new(None),
        });
        if let Some(storage) = &service.deps.storage {
            let weak = Arc::downgrade(&service);
            storage.bind_worktree_use(weak);
        }
        service
    }

    /// Spawns a background ticker that calls [`Self::tick`] every `period`.
    pub fn spawn_ticker(self: &Arc<Self>, period: Duration) {
        let service = Arc::clone(self);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(period);
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                interval.tick().await;
                service.tick().await;
            }
        });
    }

    /// One load-sample / RSS / admission / memory-guard pass (also driven by the ticker).
    pub async fn tick(&self) {
        let load = self.deps.monitor.sample();
        let now = self.deps.clock.now();
        // The lane run is heavy work too as far as background indexing goes.
        let running_heavy = {
            let state = self.lock_state();
            state.running_heavy().saturating_add(state.running_light())
        };
        self.governor
            .on_sample_with_own(&load, running_heavy, self.deps.monitor.own_cpu_percent());
        self.refresh_limits();
        let processes = {
            let state = self.lock_state();
            state
                .processes
                .iter()
                .map(|(id, process)| (*id, Arc::clone(process)))
                .collect::<Vec<_>>()
        };
        let rss_updates = sample_rss_outside_lock(&processes);
        let (warn, kill_id, warn_projects, ram_used) = {
            let mut state = self.lock_state();
            for (id, bytes) in rss_updates {
                let Some(run) = state.runs.get_mut(&id) else {
                    continue;
                };
                if !matches!(run.status(), CommandStatus::Running { .. }) {
                    continue;
                }
                run.record_rss(bytes);
                let snapshot = run.clone();
                self.deps
                    .bus
                    .publish(AppEvent::CommandSaved { run: snapshot });
            }
            state.lane.sample(&load);
            for run in close_overrun(&mut state, now) {
                self.deps.bus.publish(AppEvent::CommandSaved { run });
            }
            publish_load(
                self.deps.bus.as_ref(),
                load.clone(),
                (state.running_heavy(), state.running_light()),
                state.limits.clone(),
            );
            requeue_waiting(
                &mut state,
                &load,
                now,
                self.deps.bus.as_ref(),
                self.deps.storage.as_deref(),
            );
            let heavy = state.running_heavy_for_guard();
            let outcome = guard_decision(&load, &state.limits, &heavy, &state.guard, now);
            let warn_projects = if outcome.warn {
                projects_with_running_heavy(&state)
            } else {
                HashSet::new()
            };
            state.guard = outcome.next;
            (
                outcome.warn,
                outcome.kill,
                warn_projects,
                load.ram_used_percent,
            )
        };
        if warn {
            self.post_memory_warn_notes(&warn_projects, ram_used).await;
        }
        if let Some(id) = kill_id {
            let reason = format!("memory at {ram_used} %: newest heavy command stopped");
            if let Err(err) = self
                .kill(self.scope_of(id), id, Killer::Guard, reason)
                .await
            {
                tracing::warn!(%id, %err, "memory guard auto-kill failed");
            }
        }
        self.drain_queue().await;
    }

    async fn post_memory_warn_notes(&self, projects: &HashSet<ProjectId>, ram_used: u8) {
        let body = format!("Memory at {ram_used} %: new heavy commands wait; avoid starting more.");
        for project in projects {
            let Ok(agents) = self.deps.agents.list_by_project(*project).await else {
                continue;
            };
            let Some(coord) = agents
                .into_iter()
                .find(|agent| agent.kind() == AgentKind::Coordinator)
            else {
                continue;
            };
            let agent = coord.id();
            if let Err(err) = self
                .deps
                .deliverer
                .deliver_inbox_prompt(agent, body.clone())
                .await
            {
                tracing::warn!(%agent, %err, "memory warn note delivery failed");
            }
        }
    }

    /// Enqueues or starts a command; returns the run in `Queued` or `Running`.
    ///
    /// # Errors
    /// Validation (cwd/argv), missing project/agent, or storage failures.
    pub async fn run(&self, req: RunCommandRequest) -> AppResult<CommandRun> {
        let project = self
            .deps
            .projects
            .get(req.project)
            .await?
            .ok_or(AppError::NotFound {
                entity: "project",
                id: req.project.to_string(),
            })?;
        let agent = load_run_agent(self, &req).await?;
        let cwd = resolve_cwd(&project, agent.as_ref(), req.cwd)?;
        let class = req.class.unwrap_or_else(|| classify_command(&req.argv));
        let now = self.deps.clock.now();
        let id = CommandId::from_uuid(self.deps.ids.next_uuid());
        let mut run = CommandRun::new(
            id,
            req.project,
            req.agent,
            CommandOrigin::RunCommand,
            req.argv,
            cwd,
            class,
            req.wait,
            now,
        )?;
        run.set_context(
            req.task,
            agent.as_ref().map(|agent| agent.name().as_str().to_owned()),
            req.description.as_deref(),
        );
        super::secrets::reject_name_clash(&req.env, &req.secrets)?;
        if class.is_heavy() {
            self.lane_prepare(&run, &req.env, &req.secrets.names())
                .await;
        }
        let created = {
            let mut state = self.lock_state();
            state.launches.insert(
                id,
                super::launch::LaunchKeep {
                    env: req.env.clone(),
                    secret_names: req.secrets.names(),
                    wait: req.wait,
                },
            );
            state.envs.insert(id, req.env);
            state.secrets.insert(id, req.secrets);
            state.runs.insert(id, run.clone());
            state.watch_run(id);
            state.outputs.insert(id, std::collections::VecDeque::new());
            if class.is_heavy() {
                state.queue.push_back(id);
            }
            run
        };
        self.deps.bus.publish(AppEvent::CommandSaved {
            run: created.clone(),
        });
        self.record(id).await;
        if class.is_heavy() {
            self.requeue_waiting_now();
            self.drain_queue().await;
        } else if let Some(arc) = self.upgrade() {
            start_process(arc, id).await;
        }
        self.get(ProjectScope::Project(req.project), id)
    }

    pub(super) async fn on_run_finished(
        &self,
        run: CommandRun,
        kill: Option<(Killer, String)>,
        digest: Option<(DigestTap, Vec<String>)>,
    ) {
        self.lane_record(&run).await;
        if self.is_stopping() {
            // The next start reports it; the owner's session is closing now.
            self.record(run.id()).await;
            return;
        }
        if let Some((ref by, ref reason)) = kill {
            deliver_kill_notify(self, &run, by, reason).await;
        }
        if digest.is_none() && kill.is_none() {
            super::output_bytes::record_raw_id(self, run.id(), 0).await;
        }
        let (tap, failures) = digest.unwrap_or_default();
        self.store_digest(&run, &tap, &failures);
        deliver_result_notify(self, &run, &tap, &failures).await;
        self.record(run.id()).await;
        self.drain_queue().await;
    }

    pub(super) async fn drain_queue(&self) {
        if self.is_stopping() {
            return;
        }
        // Before a heavy command starts, make sure the build output leaves room for it.
        let waiting = !self.lock_state().queue.is_empty();
        if waiting && let Some(storage) = &self.deps.storage {
            storage.enforce_build_budget().await;
        }
        loop {
            let load = self.deps.monitor.sample();
            let now = self.deps.clock.now();
            self.refresh_limits();
            let next = {
                let mut state = self.lock_state();
                requeue_waiting(
                    &mut state,
                    &load,
                    now,
                    self.deps.bus.as_ref(),
                    self.deps.storage.as_deref(),
                );
                next_admitted(&mut state, &load, self.deps.storage.as_deref())
                    .or_else(|| next_light(&mut state, &load, self.deps.storage.as_deref()))
            };
            let Some(id) = next else {
                break;
            };
            let Some(arc) = self.upgrade() else {
                break;
            };
            start_process(arc, id).await;
        }
    }

    pub(super) fn refresh_limits(&self) {
        let limits = self.governor.limits();
        let light_lane = self.governor.light_lane();
        let mut state = self.lock_state();
        state.limits = limits;
        state.lane.enabled = light_lane;
    }

    pub(super) fn lock_state(&self) -> MutexGuard<'_, State> {
        crate::services::lock(&self.state)
    }

    pub(super) fn upgrade(&self) -> Option<Arc<Self>> {
        self.self_weak.upgrade()
    }
}
