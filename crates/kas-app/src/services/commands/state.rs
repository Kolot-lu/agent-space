//! In-memory command queue state (never held across `.await`).

use super::guard::GuardState;
use super::lane::Lane;
use super::launch::LaunchKeep;
use super::stop::is_stoppable_origin;
use crate::ports::CommandLimits;
use crate::services::notice_limit::NoticeLimit;
use crate::services::secrets::ResolvedSecrets;
use kas_domain::{
    CommandId, CommandRun, CommandStatus, CommandStep, DomainError, Killer, ProjectId, QueueReason,
    Redactor,
};
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::Arc;
use time::OffsetDateTime;
use tokio::sync::watch;
use tokio::time::Instant;

/// Max lines kept per run in the output ring buffer.
pub(super) const OUTPUT_RING: usize = 2_000;
/// Finished runs retained for phase-1 listing.
pub(super) const FINISHED_KEEP: usize = 20;
/// Rendered digests retained after a run finishes.
pub(super) const DIGEST_KEEP: usize = 200;

/// Shared handle to a live process (kill + line reader).
pub(super) type LiveProcess = Arc<dyn crate::ports::RunningProcess>;

/// Mutable service state guarded by one mutex.
pub(super) struct State {
    pub(super) limits: CommandLimits,
    /// Heavy commands waiting to start (FIFO inside each project).
    pub(super) queue: VecDeque<CommandId>,
    /// The daemon is stopping: nothing starts, no result is announced.
    pub(super) stopping: bool,
    /// Project of the last heavy run admitted from the queue.
    pub(super) last_admitted_project: Option<ProjectId>,
    /// Heavy ids popped for start but not yet `Running` (counts toward the cap).
    pub(super) starting: HashSet<CommandId>,
    pub(super) runs: HashMap<CommandId, CommandRun>,
    pub(super) outputs: HashMap<CommandId, VecDeque<String>>,
    pub(super) processes: HashMap<CommandId, LiveProcess>,
    /// Kill intent recorded before `kill_tree` so the first finisher applies
    /// [`CommandStep::Kill`] instead of racing an exit.
    pub(super) kill_requests: HashMap<CommandId, (Killer, String)>,
    /// Env captured at `run` time (consumed when the process starts).
    pub(super) envs: HashMap<CommandId, Vec<(String, String)>>,
    /// Resolved secrets held until spawn. Values never enter [`CommandRun`].
    pub(super) secrets: HashMap<CommandId, ResolvedSecrets>,
    /// Env and secret names kept so a rotated secret can restart the same request.
    pub(super) launches: HashMap<CommandId, LaunchKeep>,
    /// Per-run redactor kept until the process finishes.
    pub(super) redactors: HashMap<CommandId, Redactor>,
    /// Finished ids in completion order (capped).
    pub(super) finished: VecDeque<CommandId>,
    pub(super) result_notified: HashSet<CommandId>,
    pub(super) kill_notified: HashSet<CommandId>,
    /// Last progress publish time per running id (throttle ≤ 1/s).
    pub(super) last_progress_at: HashMap<CommandId, Instant>,
    /// Light-lane bookkeeping.
    pub(super) lane: Lane,
    /// Memory-guard kill cool-down.
    pub(super) guard: GuardState,
    /// When each project last heard that commands wait for memory.
    pub(super) memory_notices: NoticeLimit,
    /// Finish waiters keyed by run id.
    pub(super) finish_tx: HashMap<CommandId, watch::Sender<bool>>,
    /// Keeps the watch channel open until the run is forgotten.
    finish_rx: HashMap<CommandId, watch::Receiver<bool>>,
    /// Rendered digests of recently finished runs.
    pub(super) digests: HashMap<CommandId, String>,
    /// Digest ids in insertion order (capped by [`DIGEST_KEEP`]).
    pub(super) digest_order: VecDeque<CommandId>,
}

impl State {
    pub(super) fn new(limits: CommandLimits) -> Self {
        Self {
            limits,
            queue: VecDeque::new(),
            stopping: false,
            last_admitted_project: None,
            starting: HashSet::new(),
            runs: HashMap::new(),
            outputs: HashMap::new(),
            processes: HashMap::new(),
            kill_requests: HashMap::new(),
            envs: HashMap::new(),
            secrets: HashMap::new(),
            launches: HashMap::new(),
            redactors: HashMap::new(),
            finished: VecDeque::new(),
            result_notified: HashSet::new(),
            kill_notified: HashSet::new(),
            last_progress_at: HashMap::new(),
            lane: Lane::default(),
            guard: GuardState::default(),
            memory_notices: NoticeLimit::default(),
            finish_tx: HashMap::new(),
            finish_rx: HashMap::new(),
            digests: HashMap::new(),
            digest_order: VecDeque::new(),
        }
    }

    /// Running heavy stoppable runs with a start time (Observed excluded).
    pub(super) fn running_heavy_for_guard(&self) -> Vec<(CommandId, OffsetDateTime)> {
        self.runs
            .values()
            .filter(|run| is_running_heavy(run) && is_stoppable_origin(run.origin()))
            .filter_map(|run| run.started_at().map(|started| (run.id(), started)))
            .collect()
    }

    /// Projects with a heavy command that waits for memory and that may be told so now; each
    /// is told at most once per quarter hour.
    pub(super) fn memory_notice_projects(&mut self, now: OffsetDateTime) -> Vec<ProjectId> {
        let waiting: BTreeSet<ProjectId> = self
            .runs
            .values()
            .filter(|run| {
                matches!(
                    run.status(),
                    CommandStatus::Queued {
                        reason: QueueReason::Memory { .. },
                        ..
                    }
                )
            })
            .map(CommandRun::project)
            .collect();
        waiting
            .into_iter()
            .filter(|project| self.memory_notices.allow_memory_notice(*project, now))
            .collect()
    }

    /// Moves `id` to the front of `project`'s queued runs.
    pub(super) fn move_queued_to_project_front(&mut self, id: CommandId, project: ProjectId) {
        super::fair_order::move_to_project_front(&mut self.queue, &self.runs, id, project);
    }

    /// Queued heavy runs in current queue order, skipping ids without a snapshot.
    pub(super) fn queued_waiting(&self) -> Vec<super::fair_order::QueuedRun> {
        self.queue
            .iter()
            .filter_map(|id| {
                self.runs.get(id).map(|run| super::fair_order::QueuedRun {
                    id: *id,
                    project: run.project(),
                })
            })
            .collect()
    }

    /// Heavy commands that count toward the cap: running ones plus those between admit-pop and
    /// `Start`. The light lane run is not one of them.
    pub(super) fn running_heavy(&self) -> u32 {
        u32::try_from(self.heavy_ids().len()).unwrap_or(u32::MAX)
    }

    /// Commands in the light lane, started or starting.
    pub(super) fn running_light(&self) -> u32 {
        u32::try_from(self.light_ids().len()).unwrap_or(u32::MAX)
    }

    pub(super) fn heavy_ids(&self) -> Vec<CommandId> {
        self.active_ids(false)
    }

    pub(super) fn light_ids(&self) -> Vec<CommandId> {
        self.active_ids(true)
    }

    fn active_ids(&self, light_lane: bool) -> Vec<CommandId> {
        let running = self
            .runs
            .values()
            .filter(|run| is_running_heavy(run) && !self.starting.contains(&run.id()))
            .filter(|run| run.light_lane() == light_lane)
            .map(CommandRun::id);
        let starting = self
            .starting
            .iter()
            .copied()
            .filter(|id| self.runs.get(id).is_some_and(CommandRun::light_lane) == light_lane);
        running.chain(starting).collect()
    }

    pub(super) fn push_output_line(&mut self, id: CommandId, line: String) {
        let buf = self.outputs.entry(id).or_default();
        if buf.len() >= OUTPUT_RING {
            buf.pop_front();
        }
        buf.push_back(line);
    }

    pub(super) fn output_tail(&self, id: CommandId, tail: usize) -> Vec<String> {
        let Some(buf) = self.outputs.get(&id) else {
            return Vec::new();
        };
        buf.iter().rev().take(tail).cloned().rev().collect()
    }

    /// Applies a terminal step, records the finished id, and returns a snapshot.
    ///
    /// Returns `Ok(None)` when the id is missing or already finished.
    pub(super) fn finish(
        &mut self,
        id: CommandId,
        step: CommandStep,
        now: OffsetDateTime,
    ) -> Result<Option<CommandRun>, DomainError> {
        let Some(run) = self.runs.get_mut(&id) else {
            return Ok(None);
        };
        if run.status().is_finished() {
            return Ok(None);
        }
        run.apply(step, now)?;
        let snapshot = run.clone();
        self.remember_finished(id);
        Ok(Some(snapshot))
    }

    /// Records a finished id and drops the oldest when over [`FINISHED_KEEP`].
    pub(super) fn remember_finished(&mut self, id: CommandId) {
        self.finished.push_back(id);
        while self.finished.len() > FINISHED_KEEP {
            if let Some(old) = self.finished.pop_front() {
                self.forget_run(old);
            }
        }
    }

    /// Drops the env, secret values and redactor held for a run that will not start.
    pub(super) fn drop_spawn_inputs(&mut self, id: CommandId) {
        self.envs.remove(&id);
        self.secrets.remove(&id);
        self.redactors.remove(&id);
    }

    /// Removes all per-run maps/sets for an evicted finished id.
    pub(super) fn forget_run(&mut self, id: CommandId) {
        self.runs.remove(&id);
        self.outputs.remove(&id);
        self.processes.remove(&id);
        self.kill_requests.remove(&id);
        self.drop_spawn_inputs(id);
        self.launches.remove(&id);
        self.starting.remove(&id);
        self.result_notified.remove(&id);
        self.kill_notified.remove(&id);
        self.last_progress_at.remove(&id);
        self.lane.forget(id);
        self.finish_tx.remove(&id);
        self.finish_rx.remove(&id);
    }

    /// Registers a finish waiter for a newly created run.
    pub(super) fn watch_run(&mut self, id: CommandId) {
        let (tx, rx) = watch::channel(false);
        self.finish_tx.insert(id, tx);
        self.finish_rx.insert(id, rx);
    }

    /// Subscribes to the finish waiter of `id`.
    pub(super) fn finish_watch(
        &self,
        id: CommandId,
    ) -> Result<watch::Receiver<bool>, crate::AppError> {
        self.finish_tx
            .get(&id)
            .map(watch::Sender::subscribe)
            .ok_or(crate::AppError::NotFound {
                entity: "command",
                id: id.to_string(),
            })
    }

    pub(super) fn signal_finished(&self, id: CommandId) {
        if let Some(tx) = self.finish_tx.get(&id) {
            let _ = tx.send(true);
        }
    }

    /// Keeps the last [`DIGEST_KEEP`] rendered digests.
    pub(super) fn remember_digest(&mut self, id: CommandId, body: String) {
        if self.digests.insert(id, body).is_none() {
            self.digest_order.push_back(id);
        }
        while self.digest_order.len() > DIGEST_KEEP {
            if let Some(old) = self.digest_order.pop_front() {
                self.digests.remove(&old);
            }
        }
    }

    pub(super) fn get_run(&self, id: CommandId) -> Result<&CommandRun, crate::AppError> {
        self.runs.get(&id).ok_or(crate::AppError::NotFound {
            entity: "command",
            id: id.to_string(),
        })
    }

    /// Records kill intent so whichever path finishes the run applies [`CommandStep::Kill`].
    pub(super) fn request_kill(&mut self, id: CommandId, by: Killer, reason: String) {
        self.kill_requests.insert(id, (by, reason));
    }

    /// Drops a previously recorded kill intent (for example when `kill_tree` fails).
    pub(super) fn clear_kill_request(&mut self, id: CommandId) {
        self.kill_requests.remove(&id);
    }

    /// Takes the kill intent for `id`, if `kill()` recorded one.
    pub(super) fn take_kill_request(&mut self, id: CommandId) -> Option<(Killer, String)> {
        self.kill_requests.remove(&id)
    }
}

fn is_running_heavy(run: &CommandRun) -> bool {
    matches!(run.status(), CommandStatus::Running { .. }) && run.class().is_heavy()
}
