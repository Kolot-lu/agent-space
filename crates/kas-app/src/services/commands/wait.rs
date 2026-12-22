//! Wait for a run to finish and read its rendered digest.

use super::CommandService;
use super::log_tap::{DigestTap, digest_body};
use crate::AppResult;
use kas_domain::{CommandId, CommandRun};

impl CommandService {
    /// Resolves when `id` reaches a finished status.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] when the id is unknown.
    pub async fn wait_finished(&self, id: CommandId) -> AppResult<CommandRun> {
        let mut rx = {
            let state = self.lock_state();
            let _ = state.get_run(id)?;
            state.finish_watch(id)?
        };
        loop {
            {
                let state = self.lock_state();
                let run = state.get_run(id)?;
                if run.status().is_finished() && *rx.borrow() {
                    return Ok(run.clone());
                }
            }
            if rx.changed().await.is_err() {
                return self.lock_state().get_run(id).cloned();
            }
        }
    }

    /// Rendered digest kept when the run finished, if still retained.
    #[must_use]
    pub fn digest(&self, id: CommandId) -> Option<String> {
        self.lock_state().digests.get(&id).cloned()
    }

    pub(super) fn store_digest(&self, run: &CommandRun, tap: &DigestTap, failures: &[String]) {
        let body = digest_body(run, failures, tap);
        let mut state = self.lock_state();
        state.remember_digest(run.id(), body);
        state.signal_finished(run.id());
    }
}
