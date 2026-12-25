//! Agent session policy (idle timeouts, live-session cap) and the slot/queue snapshot.

use crate::{AppError, AppResult};
use kas_domain::{AgentId, AgentKind, ProjectId, QueuedPromptId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Longest idle timeout the policy accepts, in minutes (one day).
pub const MAX_IDLE_MINUTES: u32 = 1440;
/// Largest manual live-session cap.
pub const MAX_LIVE_CAP: u32 = 64;

/// When the daemon closes idle agent sessions and how many may run at once (per device).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionPolicy {
    /// Close an idle worker's session after this many minutes; 0 = never.
    pub worker_idle_minutes: u32,
    /// Same for coordinators; 0 = never.
    pub coordinator_idle_minutes: u32,
    /// Close the assignee's session when its task is approved.
    pub sleep_on_task_done: bool,
    /// Most agent processes alive at once on this device.
    pub live_cap: LiveCap,
}

impl Default for SessionPolicy {
    fn default() -> Self {
        Self {
            worker_idle_minutes: 15,
            coordinator_idle_minutes: 60,
            sleep_on_task_done: true,
            live_cap: LiveCap::Auto,
        }
    }
}

impl SessionPolicy {
    /// Checks the bounds.
    ///
    /// # Errors
    /// [`AppError::Validation`] when a timeout is above [`MAX_IDLE_MINUTES`] or the manual cap
    /// is outside `1..=MAX_LIVE_CAP`.
    pub fn validate(&self) -> AppResult<()> {
        if self.worker_idle_minutes > MAX_IDLE_MINUTES
            || self.coordinator_idle_minutes > MAX_IDLE_MINUTES
        {
            return Err(AppError::Validation(format!(
                "idle timeout must be at most {MAX_IDLE_MINUTES} minutes"
            )));
        }
        if let LiveCap::Manual { cap } = self.live_cap
            && !(1..=MAX_LIVE_CAP).contains(&cap)
        {
            return Err(AppError::Validation(format!(
                "live session limit must be between 1 and {MAX_LIVE_CAP}"
            )));
        }
        Ok(())
    }

    /// Idle timeout in minutes for an agent of `kind` (0 = never).
    #[must_use]
    pub const fn idle_minutes(&self, kind: AgentKind) -> u32 {
        match kind {
            AgentKind::Coordinator => self.coordinator_idle_minutes,
            AgentKind::Worker => self.worker_idle_minutes,
        }
    }
}

/// Live-session cap: derived from the device or set by the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LiveCap {
    /// Derived from RAM and the device profile.
    Auto,
    /// Fixed by the user.
    Manual {
        /// Most live sessions.
        cap: u32,
    },
}

/// Why an agent waits in the start queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueuedKind {
    /// A new agent whose first session has not started yet.
    Spawn,
    /// An asleep agent waiting for a slot to wake.
    Wake,
}

/// One queued start, in queue order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueuedStartView {
    /// Queued agent.
    pub agent: AgentId,
    /// Its project.
    pub project: ProjectId,
    /// Spawn or wake.
    pub kind: QueuedKind,
    /// When it was queued.
    pub since: OffsetDateTime,
    /// Whether a prompt waits to be sent after the start.
    pub has_prompt: bool,
}

/// Live sessions, cap and the queue on this device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSlotsView {
    /// Sessions whose process is alive, plus starts in progress.
    pub live: u32,
    /// Effective cap.
    pub cap: u32,
    /// Queued starts, first to start first.
    pub queued: Vec<QueuedStartView>,
    /// Agents whose session is closed (`Asleep`).
    pub asleep: u32,
    /// Agents waiting on a provider limit whose session is closed.
    pub asleep_with_limit: Vec<AgentId>,
    /// Idle agents not put to sleep because a preview server runs in their workspace.
    pub kept_awake: Vec<AgentId>,
}

/// What happened to a prompt sent to an agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptDelivery {
    /// The live session accepted it.
    Sent,
    /// The agent waits for a session slot; the prompt is sent when it starts.
    Queued {
        /// 1-based place in the start queue.
        position: u32,
    },
    /// The running turn received it (live steering).
    Steered,
    /// Stored until the running turn ends, then sent with any other queued prompts.
    QueuedForTurn {
        /// The stored prompt.
        id: QueuedPromptId,
        /// 1-based place among the agent's queued prompts.
        position: u32,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_validate() {
        let policy = SessionPolicy::default();
        assert!(policy.validate().is_ok());
        assert_eq!(policy.idle_minutes(AgentKind::Worker), 15);
        assert_eq!(policy.idle_minutes(AgentKind::Coordinator), 60);
    }

    #[test]
    fn bounds_are_checked() {
        let long = SessionPolicy {
            worker_idle_minutes: MAX_IDLE_MINUTES + 1,
            ..SessionPolicy::default()
        };
        assert!(matches!(long.validate(), Err(AppError::Validation(_))));
        for cap in [0, MAX_LIVE_CAP + 1] {
            let policy = SessionPolicy {
                live_cap: LiveCap::Manual { cap },
                ..SessionPolicy::default()
            };
            assert!(matches!(policy.validate(), Err(AppError::Validation(_))));
        }
    }

    #[test]
    fn live_cap_json_shape() {
        let json = serde_json::to_value(LiveCap::Manual { cap: 6 }).unwrap_or_default();
        assert_eq!(json, serde_json::json!({"type": "manual", "cap": 6}));
    }
}
