//! Controllable [`SystemMonitor`] with a settable load sample.

use crate::ports::{SystemLoad, SystemMonitor};
use crate::testing::util::lock;
use std::sync::Mutex;
use time::OffsetDateTime;

/// Controllable [`SystemMonitor`] with a settable load sample.
#[derive(Debug)]
pub struct FakeSystemMonitor {
    load: Mutex<SystemLoad>,
}

impl FakeSystemMonitor {
    /// Creates a monitor with a zeroed load at UNIX epoch.
    #[must_use]
    pub fn new() -> Self {
        Self {
            load: Mutex::new(SystemLoad {
                ram_used_percent: 0,
                ram_total_bytes: 0,
                ram_available_bytes: 0,
                swap_used_percent: 0,
                cpu_percent: 0,
                sampled_at: OffsetDateTime::UNIX_EPOCH,
            }),
        }
    }

    /// Replaces the sample returned by [`SystemMonitor::sample`].
    pub fn set_load(&self, load: SystemLoad) {
        *lock(&self.load) = load;
    }

    /// Quiet personal-laptop sample: 16 GiB, 20 % RAM used, CPU 10 %.
    #[must_use]
    pub fn idle_personal_load() -> SystemLoad {
        SystemLoad {
            ram_used_percent: 20,
            ram_total_bytes: 16 << 30,
            ram_available_bytes: 12 << 30,
            swap_used_percent: 0,
            cpu_percent: 10,
            sampled_at: OffsetDateTime::UNIX_EPOCH,
        }
    }

    /// Load sample that admits heavy work under default [`crate::CommandLimits`].
    #[must_use]
    pub fn admitting_load() -> SystemLoad {
        SystemLoad {
            ram_used_percent: 40,
            ram_total_bytes: 16 << 30,
            ram_available_bytes: 10 << 30,
            swap_used_percent: 0,
            cpu_percent: 20,
            sampled_at: OffsetDateTime::UNIX_EPOCH,
        }
    }

    /// Load sample with the given used-RAM percent (16 GiB total, CPU 20 %).
    #[must_use]
    pub fn load_with_ram(ram_used_percent: u8) -> SystemLoad {
        let mut load = Self::admitting_load();
        load.ram_used_percent = ram_used_percent;
        load.ram_available_bytes =
            u64::from(100u8.saturating_sub(ram_used_percent)) * (load.ram_total_bytes / 100);
        load
    }

    /// Sets [`Self::admitting_load`] as the current sample.
    pub fn set_admitting_load(&self) {
        self.set_load(Self::admitting_load());
    }
}

impl Default for FakeSystemMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemMonitor for FakeSystemMonitor {
    fn sample(&self) -> SystemLoad {
        lock(&self.load).clone()
    }
}
