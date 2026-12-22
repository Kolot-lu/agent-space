//! Command-output byte counters. Failures are logged and never fail a run or reply.

use super::CommandService;
use super::log_tap::DigestTap;
use crate::ProjectScope;
use crate::ports::OutputRunRef;
use kas_domain::{CommandId, CommandRun};

impl CommandService {
    /// Adds `bytes` to the delivered count of a visible run. Unknown or foreign ids are a no-op.
    pub async fn note_delivered(&self, scope: ProjectScope, id: CommandId, bytes: u64) {
        let Some(run) = self.visible_run(scope, id) else {
            return;
        };
        record_delivered(self, &run, bytes).await;
    }

    fn visible_run(&self, scope: ProjectScope, id: CommandId) -> Option<CommandRun> {
        let state = self.lock_state();
        let run = state.get_run(id).ok()?;
        scope.check_ref(run).ok()?;
        Some(run.clone())
    }
}

/// Writes the digest tap's raw byte count when a run ends.
pub(super) async fn record_ended(service: &CommandService, id: CommandId, tap: &DigestTap) {
    record_raw_id(service, id, tap.raw_bytes).await;
}

/// Writes a raw count for `id` when the run is still in memory.
pub(super) async fn record_raw_id(service: &CommandService, id: CommandId, raw_bytes: u64) {
    let Some(run) = service.lock_state().runs.get(&id).cloned() else {
        return;
    };
    record_raw(service, &run, raw_bytes).await;
}

/// Records a delivered result-prompt length for `id`.
pub(super) async fn record_prompt(service: &CommandService, id: CommandId, bytes: u64) {
    let Some(run) = service.lock_state().runs.get(&id).cloned() else {
        return;
    };
    record_delivered(service, &run, bytes).await;
}

enum OutputCount {
    Raw(u64),
    Delivered(u64),
}

async fn record_raw(service: &CommandService, run: &CommandRun, raw_bytes: u64) {
    record(service, run, OutputCount::Raw(raw_bytes)).await;
}

async fn record_delivered(service: &CommandService, run: &CommandRun, bytes: u64) {
    record(service, run, OutputCount::Delivered(bytes)).await;
}

async fn record(service: &CommandService, run: &CommandRun, count: OutputCount) {
    let Some(repo) = &service.deps.output_bytes else {
        return;
    };
    let Some(run_ref) = run_ref(run) else {
        return;
    };
    let result = match count {
        OutputCount::Raw(raw_bytes) => repo.set_raw(&run_ref, raw_bytes).await,
        OutputCount::Delivered(bytes) => repo.add_delivered(&run_ref, bytes).await,
    };
    if let Err(err) = result {
        tracing::warn!(id = %run.id(), %err, "command output bytes write failed");
    }
}

fn run_ref(run: &CommandRun) -> Option<OutputRunRef> {
    Some(OutputRunRef {
        run: run.id(),
        project: run.project(),
        agent: Some(run.agent()?),
        at: run.queued_at(),
    })
}
