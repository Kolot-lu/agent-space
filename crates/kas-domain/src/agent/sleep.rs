//! Why an agent's session was closed while the agent stays usable.

use serde::{Deserialize, Serialize};

/// Reason recorded with [`crate::AgentEventKind::SessionClosed`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SleepReason {
    /// The agent's task was approved.
    TaskDone,
    /// The agent was idle longer than its idle timeout.
    IdleTimeout {
        /// Timeout that elapsed, in minutes.
        minutes: u32,
    },
    /// Free memory dropped below the warn threshold.
    LowMemory {
        /// RAM used when the session was closed.
        used_percent: u8,
    },
    /// Evicted so a queued start could run under the live-session cap.
    SlotNeeded,
    /// Closed on request (UI or coordinator).
    Manual,
    /// The agent was idle when the daemon started; no session survived the restart.
    DaemonRestart,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serde_shape() {
        let json = serde_json::to_value(SleepReason::IdleTimeout { minutes: 15 }).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"type": "idle_timeout", "minutes": 15})
        );
        let back: SleepReason = serde_json::from_value(json).unwrap();
        assert_eq!(back, SleepReason::IdleTimeout { minutes: 15 });
    }
}
