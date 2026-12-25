//! Agent session policy, live-session slots and prompt delivery on the wire.

use crate::ids::{AgentId, ProjectId, QueuedPromptId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Most agent processes alive at once on this device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LiveCap {
    /// Derived from RAM and the device profile.
    Auto,
    /// Chosen by the user (1..=64).
    Manual {
        /// Live-session cap.
        cap: u32,
    },
}

/// When idle agents' sessions are closed on this device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SessionPolicy {
    /// Close an idle worker's session after this many minutes; 0 = never.
    pub worker_idle_minutes: u32,
    /// Same for coordinators; 0 = never.
    pub coordinator_idle_minutes: u32,
    /// Close a worker's session when its task is approved.
    pub sleep_on_task_done: bool,
    /// Live-session cap.
    pub live_cap: LiveCap,
}

/// Whether a queued start creates the first session or wakes an asleep agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum QueuedStartKind {
    /// A new agent whose first session has not started yet.
    Spawn,
    /// An asleep agent waiting to wake.
    Wake,
}

/// One queued start, in queue order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct QueuedStart {
    /// Queued agent.
    pub agent: AgentId,
    /// Its project.
    pub project: ProjectId,
    /// Spawn or wake.
    pub kind: QueuedStartKind,
    /// When it was queued.
    pub since: UnixMillis,
    /// Whether a prompt waits to be sent after the start.
    pub has_prompt: bool,
}

/// Live sessions, the cap and the start queue on this device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SessionSlots {
    /// Sessions whose process is alive, plus starts in progress.
    pub live: u32,
    /// Effective cap.
    pub cap: u32,
    /// Queued starts, first to start first.
    pub queued: Vec<QueuedStart>,
    /// Agents whose session is closed.
    pub asleep: u32,
    /// Agents waiting on a provider limit whose session is closed.
    pub asleep_with_limit: Vec<AgentId>,
    /// Idle agents kept awake because a preview server runs in their workspace.
    pub kept_awake: Vec<AgentId>,
}

/// What happened to a prompt sent to an agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PromptDelivery {
    /// The live session accepted it.
    Sent,
    /// The agent waits for a session slot; the prompt is sent when it starts.
    Queued {
        /// 1-based place in the start queue.
        position: u32,
    },
    /// The agent's running turn received it (live steering).
    Steered,
    /// Stored until the running turn ends; then sent together with the other queued prompts.
    QueuedForTurn {
        /// The stored prompt (editable until sent).
        prompt: QueuedPromptId,
        /// 1-based place among the agent's queued prompts.
        position: u32,
    },
}
