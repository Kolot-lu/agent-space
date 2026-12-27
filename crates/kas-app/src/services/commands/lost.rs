//! After a daemon start: end the runs the last daemon left open and tell their owners.

use super::CommandService;
use super::log_tap::DigestTap;
use crate::AppResult;
use kas_domain::{
    AgentId, CommandClass, CommandId, CommandRun, CommandStatus, CommandStep, Killer, WaitMode,
};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// Commands listed in one notice; the rest are counted.
const LISTED: usize = 20;
/// Characters of one command line shown in the notice.
const COMMAND_CHARS: usize = 160;
const LOST: &str = "KAS restarted and lost track of this command; it may still be running";

/// One run the last daemon left, with what to say about it.
struct Lost {
    run: CommandRun,
    what: String,
}

impl CommandService {
    /// Ends every journaled run of the last daemon and sends each owner one note that lists
    /// them. Nothing is run again. An entry is removed only once its note is saved, so a
    /// crash in between reports it at the next start. Returns how many runs were reported.
    ///
    /// # Errors
    /// The journal cannot be read.
    pub async fn report_lost(&self) -> AppResult<usize> {
        let Some(journal) = &self.deps.journal else {
            return Ok(0);
        };
        let mut owners: BTreeMap<AgentId, Vec<Lost>> = BTreeMap::new();
        let mut reported = 0;
        for run in journal.list().await? {
            // A run of this daemon is not lost.
            if self.lock_state().runs.contains_key(&run.id()) {
                continue;
            }
            let lost = self.restore(run);
            match lost.run.agent() {
                Some(agent) => owners.entry(agent).or_default().push(lost),
                None => self.forget(lost.run.id()).await,
            }
        }
        for (agent, runs) in owners {
            let owner = self.deps.agents.get(agent).await?;
            if owner.is_some_and(|owner| !owner.is_removed()) {
                // A detached run or a server has nobody who ended a turn to wait for it.
                let wake = runs.iter().any(|lost| {
                    lost.run.wait() == WaitMode::Notify && lost.run.class() != CommandClass::Server
                });
                let sent = self.deps.deliverer.post_notice(agent, notice(&runs), wake);
                if let Err(err) = sent.await {
                    tracing::warn!(%agent, %err, "lost command notice failed; kept for later");
                    continue;
                }
                reported += runs.len();
            }
            for lost in runs {
                self.forget(lost.run.id()).await;
            }
        }
        Ok(reported)
    }

    /// Ends the run and puts it back among the finished ones, so its status and log answer.
    fn restore(&self, mut run: CommandRun) -> Lost {
        let (step, what) = match run.status() {
            CommandStatus::Queued { .. } => (
                Some(CommandStep::Cancel { by: Killer::Guard }),
                "was waiting in the queue and never started".to_owned(),
            ),
            CommandStatus::Running { .. } => (
                Some(CommandStep::Fail {
                    message: LOST.to_owned(),
                }),
                "was running when KAS died. KAS lost track of it, so it may still be running: \
                 check before you start it again"
                    .to_owned(),
            ),
            CommandStatus::Killed { .. } => (None, "was killed when KAS stopped".to_owned()),
            CommandStatus::Exited { code } => (
                None,
                format!("ended with exit code {code} while KAS was stopping"),
            ),
            CommandStatus::Failed { .. } => (None, "failed while KAS was stopping".to_owned()),
            CommandStatus::Cancelled { .. } => (None, "was cancelled".to_owned()),
        };
        if let Some(step) = step
            && let Err(err) = run.apply(step, self.deps.clock.now())
        {
            tracing::warn!(id = %run.id(), %err, "could not end a lost command");
        }
        let id = run.id();
        {
            let mut state = self.lock_state();
            state.runs.insert(id, run.clone());
            state.remember_finished(id);
        }
        self.store_digest(&run, &DigestTap::default(), &[]);
        Lost { run, what }
    }

    async fn forget(&self, id: CommandId) {
        let Some(journal) = &self.deps.journal else {
            return;
        };
        if let Err(err) = journal.remove(id).await {
            tracing::warn!(%id, %err, "command journal write failed");
        }
    }
}

fn notice(runs: &[Lost]) -> String {
    let mut body = "KAS restarted. These commands of yours have no result for you:".to_owned();
    for lost in runs.iter().take(LISTED) {
        let line = lost.run.argv().join(" ");
        let mut command: String = line.chars().take(COMMAND_CHARS).collect();
        if command.len() < line.len() {
            command.push('…');
        }
        // Writing into a `String` cannot fail.
        let _ = write!(
            body,
            "\n- {} `{command}` in {}: {}.",
            lost.run.id(),
            lost.run.cwd().display(),
            lost.what
        );
    }
    if runs.len() > LISTED {
        let _ = write!(body, "\n- and {} more.", runs.len() - LISTED);
    }
    body.push_str("\nKAS did not run anything again. Run a command again if you still need it.");
    body
}
