//! Device profile, load budget and resource view DTOs on the wire.

use crate::dto::CommandLimits;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Whether the machine is reserved for agents or shared with a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DeviceProfile {
    /// Server, VPS or build box.
    Dedicated,
    /// Laptop or home PC.
    Personal,
}

/// Whether the active profile was detected or chosen by the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ProfileSource {
    /// Derived from host facts.
    Detected,
    /// Overridden by the user.
    User,
}

/// Hardware facts shown to the UI. Container hints stay on the daemon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HostFacts {
    /// Logical CPU count (≥ 1).
    pub logical_cpus: u16,
    /// Total physical RAM in bytes.
    pub ram_total_bytes: u64,
    /// `None` = no battery / unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub on_battery: Option<bool>,
    /// Whether the machine has a battery.
    pub has_battery: bool,
    /// Graphical session visible to the probe.
    pub desktop_session: bool,
}

/// Load budget derived from hardware facts and the device profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ResourceBudget {
    /// Active profile.
    pub profile: DeviceProfile,
    /// Whether [`Self::profile`] was detected or chosen.
    pub source: ProfileSource,
    /// Max concurrent heavy commands.
    pub heavy_cap: u32,
    /// Threads a background job may use.
    pub background_threads: u16,
    /// CPU kept free for the person (0 on Dedicated).
    pub reserve_cpu_percent: u8,
    /// RAM kept free (admission floor).
    pub reserve_ram_percent: u8,
}

/// Whether background work may run, and with how many threads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum BackgroundGate {
    /// Run with this thread count.
    Run {
        /// Threads the job may use.
        threads: u16,
    },
    /// Skip this unit of work.
    Paused {
        /// Why the work is paused.
        reason: PauseReason,
    },
}

/// Why background work is paused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum PauseReason {
    /// Personal machine running on battery.
    OnBattery,
    /// CPU is above the pause threshold.
    CpuBusy {
        /// Sampled CPU percent.
        percent: u8,
    },
    /// Available RAM is below the pause threshold.
    MemoryLow {
        /// Available RAM percent.
        available_percent: u8,
    },
    /// A heavy command is running (Personal only).
    HeavyRunning {
        /// Running heavy command count.
        count: u32,
    },
}

/// Whether command limits follow the budget or the user's saved values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum LimitsMode {
    /// Limits are derived from the current budget.
    Auto,
    /// Limits are the user's saved values.
    Manual,
}

/// How hard background indexing works right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum IndexPace {
    /// Machine idle and plugged in: indexing runs faster.
    Fast,
    /// Gentle default pace.
    Throttled,
}

/// Snapshot of facts, budget, limits and the background gate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ResourceView {
    /// Latest host facts.
    pub facts: HostFacts,
    /// Profile detected from [`Self::facts`].
    pub detected: DeviceProfile,
    /// Current budget.
    pub budget: ResourceBudget,
    /// Auto or Manual limits.
    pub limits_mode: LimitsMode,
    /// Effective command limits.
    pub limits: CommandLimits,
    /// Limits automatic mode would apply from the current budget.
    pub auto_limits: CommandLimits,
    /// Last background gate decision.
    pub background: BackgroundGate,
    /// Whether background indexing may speed up while the machine is idle and plugged in.
    pub fast_indexing: bool,
    /// Whether a command known to be small may start beside a running heavy one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub light_lane: Option<bool>,
    /// Pace background indexing used last.
    pub index_pace: IndexPace,
}
