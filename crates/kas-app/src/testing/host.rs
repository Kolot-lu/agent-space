//! Settable [`HostProbe`] and governor helpers for tests.

use crate::CommandLimits;
use crate::EventBus;
use crate::ResourceGovernor;
use crate::ports::{HostFacts, HostProbe, LimitsMode, SettingsRepo, StoredResources};
use crate::testing::system::RecordingEventBus;
use crate::testing::util::lock;
use std::sync::{Arc, Mutex};

/// Controllable [`HostProbe`] with settable facts.
#[derive(Debug)]
pub struct FakeHostProbe {
    facts: Mutex<HostFacts>,
}

impl FakeHostProbe {
    /// Personal laptop facts: 8 CPUs, 16 GiB, battery present and on AC.
    #[must_use]
    pub fn personal_8cpu_16gb() -> HostFacts {
        HostFacts {
            logical_cpus: 8,
            ram_total_bytes: 16 << 30,
            on_battery: Some(false),
            has_battery: true,
            desktop_session: true,
            container: false,
        }
    }

    /// Creates a probe with [`Self::personal_8cpu_16gb`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            facts: Mutex::new(Self::personal_8cpu_16gb()),
        }
    }

    /// Replaces the facts returned by [`HostProbe::facts`].
    pub fn set_facts(&self, facts: HostFacts) {
        *lock(&self.facts) = facts;
    }
}

impl Default for FakeHostProbe {
    fn default() -> Self {
        Self::new()
    }
}

impl HostProbe for FakeHostProbe {
    fn facts(&self) -> HostFacts {
        lock(&self.facts).clone()
    }
}

/// Manual-mode governor on [`FakeHostProbe`] (8 CPUs, 16 GiB, Personal).
#[must_use]
pub fn manual_governor(
    settings: Arc<dyn SettingsRepo>,
    limits: CommandLimits,
) -> Arc<ResourceGovernor> {
    Arc::new(ResourceGovernor::new(
        silent_bus(),
        settings,
        Arc::new(FakeHostProbe::new()),
        StoredResources {
            profile: None,
            limits_mode: LimitsMode::Manual,
            fast_indexing: true,
            light_lane: true,
        },
        limits,
    ))
}

/// Auto-mode governor on the given probe, no profile override.
#[must_use]
pub fn auto_governor(
    settings: Arc<dyn SettingsRepo>,
    probe: Arc<dyn HostProbe>,
) -> Arc<ResourceGovernor> {
    auto_governor_on(silent_bus(), settings, probe)
}

/// Auto-mode governor that publishes [`crate::AppEvent`]s on `bus`.
#[must_use]
pub fn auto_governor_on(
    bus: Arc<dyn EventBus>,
    settings: Arc<dyn SettingsRepo>,
    probe: Arc<dyn HostProbe>,
) -> Arc<ResourceGovernor> {
    Arc::new(ResourceGovernor::new(
        bus,
        settings,
        probe,
        StoredResources {
            profile: None,
            limits_mode: LimitsMode::Auto,
            fast_indexing: true,
            light_lane: true,
        },
        CommandLimits::default(),
    ))
}

fn silent_bus() -> Arc<dyn EventBus> {
    Arc::new(RecordingEventBus::new())
}
