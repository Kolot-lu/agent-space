//! Reads the past of a command when it is queued and records it when it ends.

use super::footprint::Footprint;
use super::{Entry, rules};
use crate::ports::{COMMAND_HISTORY_KEEP, RunSample};
use crate::services::commands::CommandService;
use kas_domain::{CommandId, CommandRun, CommandStatus, SecretName};

impl CommandService {
    /// Learns what a heavy command works on and what it cost before. Without this it can
    /// neither use the lane nor let another command use it.
    pub(in crate::services::commands) async fn lane_prepare(
        &self,
        run: &CommandRun,
        env: &[(String, String)],
        secret_names: &[SecretName],
    ) {
        let footprint = Footprint::of(run.cwd(), run.argv(), env);
        let signature = footprint.signature(
            run.class(),
            run.argv().len(),
            &secret_names
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
        );
        let history = match &self.deps.history {
            Some(repo) => repo
                .recent(run.project(), &signature)
                .await
                .unwrap_or_else(|err| {
                    tracing::warn!(id = %run.id(), %err, "command history read failed");
                    Vec::new()
                }),
            None => Vec::new(),
        };
        let entry = Entry {
            project: run.project(),
            signature,
            footprint,
            history,
        };
        self.lock_state().lane.entries.insert(run.id(), entry);
    }

    /// Keeps what a finished run cost. A run stopped from outside says nothing about the
    /// command unless it was already over a limit.
    pub(in crate::services::commands) async fn lane_record(&self, run: &CommandRun) {
        let (Some(started), Some(finished)) = (run.started_at(), run.finished_at()) else {
            return;
        };
        let sample = RunSample {
            at: finished,
            duration: finished - started,
            peak_rss_bytes: run.peak_rss_bytes(),
            succeeded: matches!(run.status(), CommandStatus::Exited { code: 0 }),
        };
        let Some(signature) = self.remember_sample(run.id(), run, sample) else {
            return;
        };
        let Some(repo) = &self.deps.history else {
            return;
        };
        if let Err(err) = repo.record(run.project(), &signature, sample).await {
            tracing::warn!(id = %run.id(), %err, "command history write failed");
        }
    }

    /// Adds `sample` to the queued runs of the same command. Returns its signature when the
    /// sample is worth keeping.
    fn remember_sample(
        &self,
        id: CommandId,
        run: &CommandRun,
        sample: RunSample,
    ) -> Option<String> {
        let mut state = self.lock_state();
        let exited = matches!(run.status(), CommandStatus::Exited { .. });
        if !exited
            && !rules::over_limit(sample.duration, sample.peak_rss_bytes, state.lane.ram_total)
        {
            return None;
        }
        let signature = state.lane.entries.get(&id)?.signature.clone();
        for entry in state.lane.entries.values_mut() {
            if entry.project == run.project() && entry.signature == signature {
                entry.history.insert(0, sample);
                entry.history.truncate(COMMAND_HISTORY_KEEP);
            }
        }
        Some(signature)
    }
}
