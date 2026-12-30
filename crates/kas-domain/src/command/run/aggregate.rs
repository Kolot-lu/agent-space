//! One command run aggregate.

use super::super::{
    CommandClass, CommandId, CommandOrigin, CommandProgress, CommandStatus, CommandStep,
    QueueReason, WaitMode,
};
use crate::{AgentId, DomainError, ProjectId, TaskId};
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
    #[serde(default)]
    light_lane: bool,
    /// Who started it and why; boxed so a run stays small where it travels in an enum.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    context: Option<Box<RunContext>>,
}

/// What a run records about its start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct RunContext {
    /// The task its agent worked on when it started the command.
    task: Option<TaskId>,
    /// The agent's name when the run started, kept for an agent that is removed later.
    agent_name: Option<String>,
    /// One line on what the command is for, as its caller wrote it.
    description: Option<String>,
}

/// Longest description kept, in characters.
pub const MAX_DESCRIPTION_CHARS: usize = 80;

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
            light_lane: false,
            context: None,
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

    /// Marks the run as running in the light lane, beside a heavy command, or takes the mark
    /// off when it turns out to be heavy.
    pub fn set_light_lane(&mut self, light_lane: bool) {
        self.light_lane = light_lane;
    }

    /// Whether the run is in the light lane.
    #[must_use]
    pub fn light_lane(&self) -> bool {
        self.light_lane
    }

    /// Records who started the run and why: the task its agent works on, the agent's name and
    /// a one-line purpose. The description is cut to one line of [`MAX_DESCRIPTION_CHARS`]
    /// characters; a blank one is dropped.
    pub fn set_context(
        &mut self,
        task: Option<TaskId>,
        agent_name: Option<String>,
        description: Option<&str>,
    ) {
        let context = RunContext {
            task,
            agent_name,
            description: description.and_then(one_line),
        };
        let empty =
            context.task.is_none() && context.agent_name.is_none() && context.description.is_none();
        self.context = (!empty).then(|| Box::new(context));
    }

    /// The task its agent worked on when it started the command.
    #[must_use]
    pub fn task(&self) -> Option<TaskId> {
        self.context.as_ref().and_then(|context| context.task)
    }

    /// The agent's name when the run started.
    #[must_use]
    pub fn agent_name(&self) -> Option<&str> {
        self.context.as_ref()?.agent_name.as_deref()
    }

    /// One line on what the command is for, if its caller gave one.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.context.as_ref()?.description.as_deref()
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

/// `text` on one line, cut to [`MAX_DESCRIPTION_CHARS`] characters with an ellipsis; `None`
/// when nothing is left.
fn one_line(text: &str) -> Option<String> {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.is_empty() {
        return None;
    }
    if line.chars().count() <= MAX_DESCRIPTION_CHARS {
        return Some(line);
    }
    let kept: String = line.chars().take(MAX_DESCRIPTION_CHARS - 1).collect();
    Some(format!("{}…", kept.trim_end()))
}
