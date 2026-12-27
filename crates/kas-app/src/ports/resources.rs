//! Host facts, device profile types and the host probe port.

use crate::ports::CommandLimits;

/// Whether the machine is reserved for agents or shared with a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceProfile {
    /// Server, VPS or build box: no reserve for anyone else.
    Dedicated,
    /// Laptop or home PC: keep CPU and RAM free for the person.
    Personal,
}

impl DeviceProfile {
    /// Wire / storage label (`dedicated` | `personal`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dedicated => "dedicated",
            Self::Personal => "personal",
        }
    }

    /// Parses a wire / storage label.
    #[must_use]
    pub fn parse(label: &str) -> Option<Self> {
        match label {
            "dedicated" => Some(Self::Dedicated),
            "personal" => Some(Self::Personal),
            _ => None,
        }
    }
}

/// Whether the active profile was detected or chosen by the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProfileSource {
    /// Derived from [`HostFacts`].
    Detected,
    /// Overridden by the user.
    User,
}

impl ProfileSource {
    /// Wire / storage label (`detected` | `user`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Detected => "detected",
            Self::User => "user",
        }
    }
}

/// Hardware facts; cheap, sampled at start and on every load tick (battery may change).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostFacts {
    /// Logical CPU count (≥ 1).
    pub logical_cpus: u16,
    /// Total physical RAM in bytes.
    pub ram_total_bytes: u64,
    /// `None` = no battery / unknown.
    pub on_battery: Option<bool>,
    /// Whether the machine has a battery.
    pub has_battery: bool,
    /// macOS/Windows: true; Linux: a graphical session is visible.
    pub desktop_session: bool,
    /// `/.dockerenv` or cgroup hint (Linux), else false.
    pub container: bool,
}

/// Samples [`HostFacts`]. Implemented in `kas-runtime`.
pub trait HostProbe: Send + Sync {
    /// Returns a fresh facts snapshot.
    fn facts(&self) -> HostFacts;
}

/// Load budget derived from hardware facts and the device profile.
#[derive(Debug, Clone, PartialEq, Eq)]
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
#[derive(Debug, Clone, PartialEq, Eq)]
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
#[derive(Debug, Clone, PartialEq, Eq)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LimitsMode {
    /// Limits are derived from the current budget.
    Auto,
    /// Limits are the user's saved [`CommandLimits`].
    Manual,
}

impl LimitsMode {
    /// Wire / storage label (`auto` | `manual`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Manual => "manual",
        }
    }

    /// Parses a wire / storage label.
    #[must_use]
    pub fn parse(label: &str) -> Option<Self> {
        match label {
            "auto" => Some(Self::Auto),
            "manual" => Some(Self::Manual),
            _ => None,
        }
    }
}

/// Persisted profile override and limits mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoredResources {
    /// User override; `None` means detect from facts.
    pub profile: Option<DeviceProfile>,
    /// Auto or Manual command limits.
    pub limits_mode: LimitsMode,
    /// Whether background indexing may speed up while the machine is idle and plugged in.
    pub fast_indexing: bool,
    /// Whether a light command may start beside a running heavy one.
    pub light_lane: bool,
}

/// How hard background indexing may work right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IndexPace {
    /// Machine idle and plugged in: more threads, bigger batches, short rests.
    Fast,
    /// Default gentle pace that leaves the machine to the person.
    Throttled,
}

/// Snapshot of facts, budget, limits and the background gate.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// Whether the "index faster when idle" setting is on.
    pub fast_indexing: bool,
    /// Whether a light command may start beside a running heavy one.
    pub light_lane: bool,
    /// Pace the embed loop used last.
    pub index_pace: IndexPace,
}
