//! One command run aggregate.

use super::{
    CommandClass, CommandId, CommandOrigin, CommandProgress, CommandStatus, CommandStep,
    QueueReason, WaitMode,
};
use crate::{AgentId, DomainError, ProjectId};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

/// One command run. Fields private; constructor validates (argv non-empty, cwd absolute).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandRun {
    id: CommandId,
    project: ProjectId,
    agent: Option<AgentId>,
    origin: CommandOrigin,
    argv: Vec<String>,
    cwd: PathBuf,
    class: CommandClass,
    wait: WaitMode,
    status: CommandStatus,
    progress: Option<CommandProgress>,
    queued_at: OffsetDateTime,
    started_at: Option<OffsetDateTime>,
    finished_at: Option<OffsetDateTime>,
    peak_rss_bytes: Option<u64>,
}

impl CommandRun {
    /// Creates a queued run. Starts as `Queued { position: 0, HeavyCap { 0, 0 } }`.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `argv` is empty or `cwd` is not absolute.
    #[allow(clippy::too_many_arguments)] // binding constructor signature from the commands contract
    pub fn new(
        id: CommandId,
        project: ProjectId,
        agent: Option<AgentId>,
        origin: CommandOrigin,
        argv: Vec<String>,
        cwd: PathBuf,
        class: CommandClass,
        wait: WaitMode,
        now: OffsetDateTime,
    ) -> Result<Self, DomainError> {
        if argv.is_empty() {
            return Err(DomainError::Invalid {
                field: "argv",
                reason: "must not be empty",
            });
        }
        if !cwd.is_absolute() {
            return Err(DomainError::Invalid {
                field: "cwd",
                reason: "must be an absolute path",
            });
        }
        Ok(Self {
            id,
            project,
            agent,
            origin,
            argv,
            cwd,
            class,
            wait,
            status: CommandStatus::Queued {
                position: 0,
                reason: QueueReason::HeavyCap { running: 0, cap: 0 },
            },
            progress: None,
            queued_at: now,
            started_at: None,
            finished_at: None,
            peak_rss_bytes: None,
        })
    }

    /// Applies a status step and updates timestamps.
    ///
    /// # Errors
    /// Returns [`DomainError::InvalidTransition`] when the step is not allowed.
    pub fn apply(&mut self, step: CommandStep, now: OffsetDateTime) -> Result<(), DomainError> {
        let next = self.status.transition(step)?;
        match &next {
            CommandStatus::Running { .. } => {
                self.started_at = Some(now);
            }
            CommandStatus::Exited { .. }
            | CommandStatus::Failed { .. }
            | CommandStatus::Killed { .. }
            | CommandStatus::Cancelled { .. } => {
                self.finished_at = Some(now);
            }
            CommandStatus::Queued { .. } => {}
        }
        self.status = next;
        Ok(())
    }

    /// Replaces the parsed progress snapshot.
    pub fn set_progress(&mut self, progress: CommandProgress) {
        self.progress = Some(progress);
    }

    /// Records a resident-set sample, keeping the peak.
    pub fn record_rss(&mut self, bytes: u64) {
        self.peak_rss_bytes = Some(match self.peak_rss_bytes {
            Some(peak) => peak.max(bytes),
            None => bytes,
        });
    }

    /// Command identifier.
    #[must_use]
    pub fn id(&self) -> CommandId {
        self.id
    }

    /// Owning project.
    #[must_use]
    pub fn project(&self) -> ProjectId {
        self.project
    }

    /// Owning agent, if any (`None` when started from the UI).
    #[must_use]
    pub fn agent(&self) -> Option<AgentId> {
        self.agent
    }

    /// How KAS learned about the command.
    #[must_use]
    pub fn origin(&self) -> CommandOrigin {
        self.origin
    }

    /// Argument vector including the program.
    #[must_use]
    pub fn argv(&self) -> &[String] {
        &self.argv
    }

    /// Absolute working directory.
    #[must_use]
    pub fn cwd(&self) -> &Path {
        &self.cwd
    }

    /// Coarse command class.
    #[must_use]
    pub fn class(&self) -> CommandClass {
        self.class
    }

    /// How the caller waits for completion.
    #[must_use]
    pub fn wait(&self) -> WaitMode {
        self.wait
    }

    /// Current status.
    #[must_use]
    pub fn status(&self) -> &CommandStatus {
        &self.status
    }

    /// Latest parsed progress, if any.
    #[must_use]
    pub fn progress(&self) -> Option<&CommandProgress> {
        self.progress.as_ref()
    }

    /// When the run entered the queue.
    #[must_use]
    pub fn queued_at(&self) -> OffsetDateTime {
        self.queued_at
    }

    /// When the process started, if it has.
    #[must_use]
    pub fn started_at(&self) -> Option<OffsetDateTime> {
        self.started_at
    }

    /// When the run finished, if it has.
    #[must_use]
    pub fn finished_at(&self) -> Option<OffsetDateTime> {
        self.finished_at
    }

    /// Peak resident memory observed, if any sample was recorded.
    #[must_use]
    pub fn peak_rss_bytes(&self) -> Option<u64> {
        self.peak_rss_bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::abs_path;
    use time::Duration;
    use uuid::Uuid;

    fn ids() -> (CommandId, ProjectId) {
        (
            CommandId::from_uuid(Uuid::from_u128(1)),
            ProjectId::from_uuid(Uuid::from_u128(2)),
        )
    }

    fn sample(now: OffsetDateTime) -> CommandRun {
        let (id, project) = ids();
        CommandRun::new(
            id,
            project,
            None,
            CommandOrigin::RunCommand,
            vec!["cargo".into(), "test".into()],
            abs_path("kas-cmd-run"),
            CommandClass::Test,
            WaitMode::Notify,
            now,
        )
        .unwrap()
    }

    #[test]
    fn rejects_empty_argv_and_relative_cwd() {
        let (id, project) = ids();
        let now = OffsetDateTime::UNIX_EPOCH;
        let err = CommandRun::new(
            id,
            project,
            None,
            CommandOrigin::RunCommand,
            Vec::new(),
            abs_path("ok"),
            CommandClass::Other,
            WaitMode::Detached,
            now,
        )
        .unwrap_err();
        assert_eq!(
            err,
            DomainError::Invalid {
                field: "argv",
                reason: "must not be empty",
            }
        );
        let err = CommandRun::new(
            id,
            project,
            None,
            CommandOrigin::RunCommand,
            vec!["echo".into()],
            PathBuf::from("relative"),
            CommandClass::Other,
            WaitMode::Detached,
            now,
        )
        .unwrap_err();
        assert_eq!(
            err,
            DomainError::Invalid {
                field: "cwd",
                reason: "must be an absolute path",
            }
        );
    }

    #[test]
    fn apply_sets_timestamps() {
        let start = OffsetDateTime::UNIX_EPOCH;
        let mut run = sample(start);
        assert!(run.started_at().is_none());
        assert!(run.finished_at().is_none());
        let t1 = start + Duration::seconds(1);
        run.apply(CommandStep::Start { pid: Some(9) }, t1).unwrap();
        assert_eq!(run.started_at(), Some(t1));
        assert!(run.finished_at().is_none());
        let t2 = start + Duration::seconds(5);
        run.apply(CommandStep::Exit { code: 0 }, t2).unwrap();
        assert_eq!(run.finished_at(), Some(t2));
    }

    #[test]
    fn record_rss_keeps_peak() {
        let mut run = sample(OffsetDateTime::UNIX_EPOCH);
        run.record_rss(100);
        run.record_rss(50);
        run.record_rss(200);
        assert_eq!(run.peak_rss_bytes(), Some(200));
    }

    #[test]
    fn set_progress_stores_value() {
        let mut run = sample(OffsetDateTime::UNIX_EPOCH);
        run.set_progress(CommandProgress::Tests {
            passed: 1,
            failed: 0,
            skipped: 0,
            total: Some(2),
        });
        assert_eq!(
            run.progress(),
            Some(&CommandProgress::Tests {
                passed: 1,
                failed: 0,
                skipped: 0,
                total: Some(2),
            })
        );
    }
}
