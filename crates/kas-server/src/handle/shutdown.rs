//! UI `Shutdown` command: refuse while work is pending (unless forced), otherwise signal the
//! graceful stop; the pending-work count; and the keep-running choice of an app-started daemon.

use super::{Handler, done, failure};
use crate::mapping;
use crate::pending_work::WorkProbe;
use kas_app::ProjectScope;
use kas_protocol::{ApiError, CommandOutput, ErrorCode, Outcome};
use std::sync::Arc;

impl Handler {
    pub(super) async fn shutdown(&self, force: bool) -> Outcome {
        if !force {
            match self.work_probe().count().await {
                Ok(counts) if counts.is_empty() => {}
                Ok(_) => return busy_outcome(),
                Err(err) => return failure(err),
            }
        }
        // The drain refuses new prompts, spawns, resumes and wakes while the agents stop.
        let busy = match self.agents.begin_drain().await {
            Ok(busy) => busy,
            Err(err) => return failure(err),
        };
        if !force && !busy.is_empty() {
            // An agent started between the check and the drain: a plain stop must not end it.
            self.agents.end_drain().await;
            return busy_outcome();
        }
        // A forced stop during an update drain must stop the daemon, not swap and restart it.
        self.update.cancel_pending_apply();
        for id in busy {
            // A stop that fails leaves the agent to the process teardown after shutdown.
            if let Err(err) = self.agents.stop(ProjectScope::Owner, id).await {
                tracing::warn!(agent_id = %id, error = %err, "stop before shutdown failed");
            }
        }
        self.shutdown.request();
        done()
    }

    pub(super) async fn get_pending_work(&self) -> Outcome {
        match self.work_probe().count().await {
            Ok(counts) => Outcome::Success {
                output: CommandOutput::PendingWork {
                    work: mapping::pending_work(counts),
                },
            },
            Err(err) => failure(err),
        }
    }

    pub(super) fn set_keep_running(&self, keep: bool) -> Outcome {
        self.shutdown.set_keep_running(keep);
        done()
    }

    fn work_probe(&self) -> WorkProbe {
        WorkProbe::new(
            self.deps.clone(),
            Arc::clone(&self.agents),
            Arc::clone(&self.commands),
            Arc::clone(&self.merge_queue),
            Arc::clone(&self.update),
        )
    }
}

fn busy_outcome() -> Outcome {
    Outcome::Failure {
        error: ApiError {
            code: ErrorCode::Busy,
            message: "work is pending; refuse silent shutdown".to_owned(),
        },
    }
}
