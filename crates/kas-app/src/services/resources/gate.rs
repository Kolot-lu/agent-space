//! Pure background-work gate with CPU and RAM hysteresis.

use super::profile_table::{
    CPU_PAUSE_MARGIN, CPU_RESUME_HEADROOM, RAM_PAUSE_MARGIN, RAM_RESUME_HEADROOM,
};
use crate::ports::{
    BackgroundGate, DeviceProfile, HostFacts, PauseReason, ResourceBudget, SystemLoad,
};

/// Decides whether background work may run, using `was_paused` for hysteresis.
#[must_use]
pub fn background_gate(
    budget: &ResourceBudget,
    facts: &HostFacts,
    load: &SystemLoad,
    running_heavy: u32,
    was_paused: bool,
) -> BackgroundGate {
    if budget.profile == DeviceProfile::Personal && facts.on_battery == Some(true) {
        return BackgroundGate::Paused {
            reason: PauseReason::OnBattery,
        };
    }
    if budget.profile == DeviceProfile::Personal && running_heavy > 0 {
        return BackgroundGate::Paused {
            reason: PauseReason::HeavyRunning {
                count: running_heavy,
            },
        };
    }
    if let Some(reason) = cpu_pause(budget, load, was_paused) {
        return BackgroundGate::Paused { reason };
    }
    if let Some(reason) = ram_pause(budget, load, was_paused) {
        return BackgroundGate::Paused { reason };
    }
    BackgroundGate::Run {
        threads: budget.background_threads,
    }
}

fn cpu_pause(budget: &ResourceBudget, load: &SystemLoad, was_paused: bool) -> Option<PauseReason> {
    let pause_at = 100u8
        .saturating_sub(budget.reserve_cpu_percent)
        .saturating_sub(CPU_PAUSE_MARGIN);
    let resume_at = pause_at.saturating_sub(CPU_RESUME_HEADROOM);
    let busy = if was_paused {
        load.cpu_percent > resume_at
    } else {
        load.cpu_percent >= pause_at
    };
    busy.then_some(PauseReason::CpuBusy {
        percent: load.cpu_percent,
    })
}

fn ram_pause(budget: &ResourceBudget, load: &SystemLoad, was_paused: bool) -> Option<PauseReason> {
    let available = available_ram_percent(load);
    let pause_below = budget.reserve_ram_percent.saturating_add(RAM_PAUSE_MARGIN);
    let resume_at = pause_below.saturating_add(RAM_RESUME_HEADROOM);
    let low = if was_paused {
        available < resume_at
    } else {
        available < pause_below
    };
    low.then_some(PauseReason::MemoryLow {
        available_percent: available,
    })
}

fn available_ram_percent(load: &SystemLoad) -> u8 {
    if load.ram_total_bytes == 0 {
        return 100u8.saturating_sub(load.ram_used_percent);
    }
    let percent = u128::from(load.ram_available_bytes) * 100 / u128::from(load.ram_total_bytes);
    u8::try_from(percent.min(100)).unwrap_or(100)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::ProfileSource;
    use crate::services::resources::derive_budget;
    use time::OffsetDateTime;

    fn facts(on_battery: Option<bool>) -> HostFacts {
        HostFacts {
            logical_cpus: 8,
            ram_total_bytes: 16 << 30,
            on_battery,
            has_battery: on_battery.is_some(),
            desktop_session: true,
            container: false,
        }
    }

    fn load(cpu: u8, available: u8) -> SystemLoad {
        let total = 1_000_u64;
        SystemLoad {
            ram_used_percent: 100u8.saturating_sub(available),
            ram_total_bytes: total,
            ram_available_bytes: u64::from(available) * 10,
            swap_used_percent: 0,
            cpu_percent: cpu,
            sampled_at: OffsetDateTime::UNIX_EPOCH,
        }
    }

    fn personal() -> (HostFacts, ResourceBudget) {
        let host = facts(Some(false));
        let budget = derive_budget(&host, DeviceProfile::Personal, ProfileSource::Detected);
        (host, budget)
    }

    fn dedicated() -> (HostFacts, ResourceBudget) {
        let host = HostFacts {
            desktop_session: false,
            has_battery: false,
            on_battery: None,
            ..facts(None)
        };
        let budget = derive_budget(&host, DeviceProfile::Dedicated, ProfileSource::Detected);
        (host, budget)
    }

    #[test]
    fn personal_on_battery_pauses() {
        let host = facts(Some(true));
        let budget = derive_budget(&host, DeviceProfile::Personal, ProfileSource::Detected);
        let gate = background_gate(&budget, &host, &load(10, 80), 0, false);
        assert_eq!(
            gate,
            BackgroundGate::Paused {
                reason: PauseReason::OnBattery
            }
        );
    }

    #[test]
    fn dedicated_ignores_battery_and_heavy() {
        let (host, budget) = dedicated();
        let host = HostFacts {
            on_battery: Some(true),
            has_battery: true,
            ..host
        };
        assert!(matches!(
            background_gate(&budget, &host, &load(10, 80), 2, false),
            BackgroundGate::Run { .. }
        ));
    }

    #[test]
    fn personal_heavy_running_pauses() {
        let (host, budget) = personal();
        let gate = background_gate(&budget, &host, &load(10, 80), 1, false);
        assert_eq!(
            gate,
            BackgroundGate::Paused {
                reason: PauseReason::HeavyRunning { count: 1 }
            }
        );
    }

    #[test]
    fn personal_cpu_pause_and_hysteresis() {
        let (host, budget) = personal();
        assert!(matches!(
            background_gate(&budget, &host, &load(64, 80), 0, false),
            BackgroundGate::Run { .. }
        ));
        assert!(matches!(
            background_gate(&budget, &host, &load(65, 80), 0, false),
            BackgroundGate::Paused {
                reason: PauseReason::CpuBusy { percent: 65 }
            }
        ));
        assert!(matches!(
            background_gate(&budget, &host, &load(51, 80), 0, true),
            BackgroundGate::Paused { .. }
        ));
        assert!(matches!(
            background_gate(&budget, &host, &load(50, 80), 0, true),
            BackgroundGate::Run { .. }
        ));
    }

    #[test]
    fn personal_ram_pause_and_hysteresis() {
        let (host, budget) = personal();
        assert!(matches!(
            background_gate(&budget, &host, &load(10, 30), 0, false),
            BackgroundGate::Run { .. }
        ));
        assert!(matches!(
            background_gate(&budget, &host, &load(10, 29), 0, false),
            BackgroundGate::Paused {
                reason: PauseReason::MemoryLow {
                    available_percent: 29
                }
            }
        ));
        assert!(matches!(
            background_gate(&budget, &host, &load(10, 39), 0, true),
            BackgroundGate::Paused { .. }
        ));
        assert!(matches!(
            background_gate(&budget, &host, &load(10, 40), 0, true),
            BackgroundGate::Run { .. }
        ));
    }

    #[test]
    fn dedicated_cpu_and_ram_thresholds() {
        let (host, budget) = dedicated();
        assert!(matches!(
            background_gate(&budget, &host, &load(89, 80), 0, false),
            BackgroundGate::Run { .. }
        ));
        assert!(matches!(
            background_gate(&budget, &host, &load(90, 80), 0, false),
            BackgroundGate::Paused { .. }
        ));
        assert!(matches!(
            background_gate(&budget, &host, &load(76, 80), 0, true),
            BackgroundGate::Paused { .. }
        ));
        assert!(matches!(
            background_gate(&budget, &host, &load(75, 80), 0, true),
            BackgroundGate::Run { .. }
        ));
        assert!(matches!(
            background_gate(&budget, &host, &load(10, 15), 0, false),
            BackgroundGate::Run { .. }
        ));
        assert!(matches!(
            background_gate(&budget, &host, &load(10, 14), 0, false),
            BackgroundGate::Paused { .. }
        ));
        assert!(matches!(
            background_gate(&budget, &host, &load(10, 24), 0, true),
            BackgroundGate::Paused { .. }
        ));
        assert!(matches!(
            background_gate(&budget, &host, &load(10, 25), 0, true),
            BackgroundGate::Run { .. }
        ));
    }
}
