//! Resource view DTOs.

use kas_app::ports::{
    BackgroundGate as AppGate, DeviceProfile as AppProfile, HostFacts as AppFacts,
    IndexPace as AppPace, LimitsMode as AppMode, PauseReason as AppPause,
    ProfileSource as AppSource, ResourceBudget as AppBudget, ResourceView as AppView,
};
use kas_protocol::{
    BackgroundGate, DeviceProfile, HostFacts, IndexPace, LimitsMode, PauseReason, ProfileSource,
    ResourceBudget, ResourceView,
};

use super::command::command_limits;

/// Maps an application resource view onto the wire DTO (`HostFacts` without `container`).
#[must_use]
pub(crate) fn resource_view(view: &AppView) -> ResourceView {
    ResourceView {
        facts: host_facts(&view.facts),
        detected: device_profile(view.detected),
        budget: resource_budget(&view.budget),
        limits_mode: limits_mode(view.limits_mode),
        limits: command_limits(&view.limits),
        auto_limits: command_limits(&view.auto_limits),
        background: background_gate(&view.background),
        fast_indexing: view.fast_indexing,
        light_lane: Some(view.light_lane),
        index_pace: match view.index_pace {
            AppPace::Fast => IndexPace::Fast,
            AppPace::Throttled => IndexPace::Throttled,
        },
    }
}

/// Maps a wire profile override (`None` = detect) onto the application type.
#[must_use]
pub(crate) fn device_profile_in(profile: Option<DeviceProfile>) -> Option<AppProfile> {
    profile.map(|value| match value {
        DeviceProfile::Dedicated => AppProfile::Dedicated,
        DeviceProfile::Personal => AppProfile::Personal,
    })
}

fn host_facts(facts: &AppFacts) -> HostFacts {
    HostFacts {
        logical_cpus: facts.logical_cpus,
        ram_total_bytes: facts.ram_total_bytes,
        on_battery: facts.on_battery,
        has_battery: facts.has_battery,
        desktop_session: facts.desktop_session,
    }
}

fn device_profile(profile: AppProfile) -> DeviceProfile {
    match profile {
        AppProfile::Dedicated => DeviceProfile::Dedicated,
        AppProfile::Personal => DeviceProfile::Personal,
    }
}

fn profile_source(source: AppSource) -> ProfileSource {
    match source {
        AppSource::Detected => ProfileSource::Detected,
        AppSource::User => ProfileSource::User,
    }
}

fn resource_budget(budget: &AppBudget) -> ResourceBudget {
    ResourceBudget {
        profile: device_profile(budget.profile),
        source: profile_source(budget.source),
        heavy_cap: budget.heavy_cap,
        background_threads: budget.background_threads,
        reserve_cpu_percent: budget.reserve_cpu_percent,
        reserve_ram_percent: budget.reserve_ram_percent,
    }
}

fn limits_mode(mode: AppMode) -> LimitsMode {
    match mode {
        AppMode::Auto => LimitsMode::Auto,
        AppMode::Manual => LimitsMode::Manual,
    }
}

fn background_gate(gate: &AppGate) -> BackgroundGate {
    match gate {
        AppGate::Run { threads } => BackgroundGate::Run { threads: *threads },
        AppGate::Paused { reason } => BackgroundGate::Paused {
            reason: pause_reason(reason),
        },
    }
}

fn pause_reason(reason: &AppPause) -> PauseReason {
    match reason {
        AppPause::OnBattery => PauseReason::OnBattery,
        AppPause::CpuBusy { percent } => PauseReason::CpuBusy { percent: *percent },
        AppPause::MemoryLow { available_percent } => PauseReason::MemoryLow {
            available_percent: *available_percent,
        },
        AppPause::HeavyRunning { count } => PauseReason::HeavyRunning { count: *count },
    }
}
