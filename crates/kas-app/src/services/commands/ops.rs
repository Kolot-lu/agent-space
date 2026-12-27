//! Query, kill, cancel and limits methods for [`super::CommandService`].

use super::CommandService;
use super::queue::requeue_waiting;
use super::types::CommandFilter;
use crate::ports::{CommandLimits, SystemLoad};
use crate::{AppError, AppEvent, AppResult, ProjectScope};
use kas_domain::{CommandId, CommandRun, CommandStatus, CommandStep, Killer};

impl CommandService {
    /// Returns a snapshot of one run.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the id is unknown.
    pub fn get(&self, scope: ProjectScope, id: CommandId) -> AppResult<CommandRun> {
        scope.check(self.lock_state().get_run(id)?.clone())
    }

    /// Lists active (and optionally finished) runs matching `filter`.
    pub fn list(&self, filter: CommandFilter) -> Vec<CommandRun> {
        let state = self.lock_state();
        let mut out: Vec<CommandRun> = state
            .runs
            .values()
            .filter(|run| {
                if let Some(project) = filter.project
                    && run.project() != project
                {
                    return false;
                }
                if let Some(agent) = filter.agent
                    && run.agent() != Some(agent)
                {
                    return false;
                }
                if run.status().is_finished() {
                    return filter.include_finished && state.finished.contains(&run.id());
                }
                true
            })
            .cloned()
            .collect();
        out.sort_by_key(CommandRun::queued_at);
        out
    }

    /// Last `tail` output lines (ring buffer, max 2000 kept).
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the id is unknown.
    pub fn output(
        &self,
        scope: ProjectScope,
        id: CommandId,
        tail: usize,
    ) -> AppResult<Vec<String>> {
        let state = self.lock_state();
        let run = state.get_run(id)?;
        scope.check_ref(run)?;
        Ok(state.output_tail(id, tail))
    }

    /// Kills a running command tree. Finished runs are returned unchanged.
    ///
    /// Kill intent is recorded before [`crate::ports::RunningProcess::kill_tree`] so the
    /// run task cannot finish the same id as a plain exit.
    ///
    /// # Errors
    /// [`AppError::NotFound`] or kill failures from the process port.
    pub async fn kill(
        &self,
        scope: ProjectScope,
        id: CommandId,
        by: Killer,
        reason: String,
    ) -> AppResult<CommandRun> {
        let process = {
            let mut state = self.lock_state();
            let run = state.get_run(id)?;
            scope.check_ref(run)?;
            if run.status().is_finished() {
                return Ok(run.clone());
            }
            if !matches!(run.status(), CommandStatus::Running { .. }) {
                return Err(AppError::Validation(
                    "only a running command can be killed; cancel it while queued".to_owned(),
                ));
            }
            state.request_kill(id, by.clone(), reason.clone());
            state.processes.get(&id).cloned()
        };
        if let Some(process) = process
            && let Err(err) = process.kill_tree().await
        {
            self.lock_state().clear_kill_request(id);
            return Err(err);
        }
        self.finish_killed(id, by, reason).await
    }

    /// Applies [`CommandStep::Kill`] unless the run task already finished the id.
    async fn finish_killed(
        &self,
        id: CommandId,
        by: Killer,
        reason: String,
    ) -> AppResult<CommandRun> {
        let now = self.deps.clock.now();
        let (run, kill) = {
            let mut state = self.lock_state();
            state.processes.remove(&id);
            let kill = state
                .take_kill_request(id)
                .unwrap_or_else(|| (by.clone(), reason.clone()));
            let snapshot = state.finish(
                id,
                CommandStep::Kill {
                    by: kill.0.clone(),
                    reason: kill.1.clone(),
                },
                now,
            )?;
            match snapshot {
                Some(snapshot) => (snapshot, kill),
                None => return state.get_run(id).cloned(),
            }
        };
        self.deps
            .bus
            .publish(AppEvent::CommandSaved { run: run.clone() });
        self.on_run_finished(run.clone(), Some(kill), None).await;
        Ok(run)
    }

    /// Cancels a queued command.
    ///
    /// # Errors
    /// Validation when not queued, or [`AppError::NotFound`].
    pub fn cancel(&self, scope: ProjectScope, id: CommandId, by: Killer) -> AppResult<CommandRun> {
        let now = self.deps.clock.now();
        let run = {
            let mut state = self.lock_state();
            require_queued(
                state.get_run(id)?,
                scope,
                "only a queued command can be cancelled",
            )?;
            state.queue.retain(|queued| *queued != id);
            state.starting.remove(&id);
            state.drop_spawn_inputs(id);
            let snapshot =
                state
                    .finish(id, CommandStep::Cancel { by }, now)?
                    .ok_or(AppError::NotFound {
                        entity: "command",
                        id: id.to_string(),
                    })?;
            let load = self.deps.monitor.sample();
            requeue_waiting(
                &mut state,
                &load,
                now,
                self.deps.bus.as_ref(),
                self.deps.storage.as_deref(),
            );
            snapshot
        };
        self.deps
            .bus
            .publish(AppEvent::CommandSaved { run: run.clone() });
        if let Some(service) = self.upgrade() {
            let finished = run.clone();
            tokio::spawn(async move {
                service.on_run_finished(finished, None, None).await;
            });
        }
        Ok(run)
    }

    /// Moves a queued command to the front of its own project's turn.
    ///
    /// # Errors
    /// Validation when not queued, or [`AppError::NotFound`].
    pub fn move_to_front(&self, scope: ProjectScope, id: CommandId) -> AppResult<()> {
        let now = self.deps.clock.now();
        let mut state = self.lock_state();
        let project = require_queued(
            state.get_run(id)?,
            scope,
            "only a queued command can be moved to the front",
        )?
        .project();
        state.move_queued_to_project_front(id, project);
        let load = self.deps.monitor.sample();
        requeue_waiting(
            &mut state,
            &load,
            now,
            self.deps.bus.as_ref(),
            self.deps.storage.as_deref(),
        );
        Ok(())
    }

    /// Commands running in the light lane right now.
    #[must_use]
    pub fn running_light(&self) -> u32 {
        self.lock_state().running_light()
    }

    /// Current load sample, running heavy count and limits.
    #[must_use]
    pub fn load(&self) -> (SystemLoad, u32, CommandLimits) {
        let load = self.deps.monitor.sample();
        self.refresh_limits();
        let state = self.lock_state();
        (load, state.running_heavy(), state.limits.clone())
    }

    /// Replaces admission / memory-guard limits, switches to Manual, persists, and re-runs admission.
    ///
    /// # Errors
    /// [`AppError::Validation`] when thresholds are inconsistent; storage failures from the
    /// settings port.
    pub async fn set_limits(&self, limits: CommandLimits) -> AppResult<()> {
        self.governor.set_manual_limits(limits).await?;
        self.reapply_limits();
        Ok(())
    }

    /// Switches command limits back to Auto (derived from the budget) and re-runs admission.
    ///
    /// # Errors
    /// Storage failures from the settings port.
    pub async fn use_automatic_limits(&self) -> AppResult<()> {
        self.governor.use_automatic_limits().await?;
        self.reapply_limits();
        Ok(())
    }

    fn reapply_limits(&self) {
        self.requeue_waiting_now();
        if let Some(service) = self.upgrade() {
            tokio::spawn(async move {
                service.drain_queue().await;
            });
        }
    }

    /// Kills every running process tree (daemon shutdown). Queued runs do not start, and
    /// owners hear of both from [`Self::report_lost`] after the next start.
    pub async fn shutdown(&self) {
        let running: Vec<CommandId> = {
            let mut state = self.lock_state();
            state.stopping = true;
            state
                .runs
                .iter()
                .filter(|(_, run)| matches!(run.status(), CommandStatus::Running { .. }))
                .map(|(id, _)| *id)
                .collect()
        };
        for id in running {
            let _ = self
                .kill(
                    self.scope_of(id),
                    id,
                    Killer::Guard,
                    "daemon shutting down".to_owned(),
                )
                .await;
            // The run task may have ended it first; the entry is written before we return.
            self.record(id).await;
        }
    }

    pub(super) fn scope_of(&self, id: CommandId) -> ProjectScope {
        self.lock_state()
            .runs
            .get(&id)
            .map_or(ProjectScope::Owner, |run| {
                ProjectScope::Project(run.project())
            })
    }
}

fn require_queued<'a>(
    run: &'a CommandRun,
    scope: ProjectScope,
    message: &str,
) -> AppResult<&'a CommandRun> {
    scope.check_ref(run)?;
    if matches!(run.status(), CommandStatus::Queued { .. }) {
        Ok(run)
    } else {
        Err(AppError::Validation(message.to_owned()))
    }
}
