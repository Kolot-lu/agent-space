//! Pure profile detection, budget derivation and derived command limits.

use super::profile_table::{
    BYTES_PER_GIB, LIVE_CAP_DEDICATED_NUM, LIVE_CAP_DEN, LIVE_CAP_MAX, LIVE_CAP_MIN,
    LIVE_CAP_PERSONAL_NUM, policy_for,
};
use crate::ports::{CommandLimits, DeviceProfile, HostFacts, ProfileSource, ResourceBudget};

/// `Personal` when the machine has a battery or a desktop session; otherwise `Dedicated`.
#[must_use]
pub fn detect_profile(facts: &HostFacts) -> DeviceProfile {
    if facts.has_battery || facts.desktop_session {
        DeviceProfile::Personal
    } else {
        DeviceProfile::Dedicated
    }
}

/// Builds a [`ResourceBudget`] from facts, the active profile and its source.
#[must_use]
pub fn derive_budget(
    facts: &HostFacts,
    profile: DeviceProfile,
    source: ProfileSource,
) -> ResourceBudget {
    let policy = policy_for(profile);
    let cpus = cpu_count(facts);
    let ram_gb = ram_gib(facts);
    ResourceBudget {
        profile,
        source,
        heavy_cap: clamp_u32(
            (cpus / policy.heavy_cpu_div).min(ram_gb / policy.heavy_ram_div),
            policy.heavy_min,
            policy.heavy_max,
        ),
        background_threads: background_threads(cpus, policy.bg_div, policy.bg_min, policy.bg_max),
        reserve_cpu_percent: policy.reserve_cpu,
        reserve_ram_percent: policy.reserve_ram,
    }
}

/// Command limits derived from `budget`. `facts` is accepted for the contract signature.
#[must_use]
pub fn derived_limits(budget: &ResourceBudget, facts: &HostFacts) -> CommandLimits {
    let _ = facts;
    let policy = policy_for(budget.profile);
    CommandLimits {
        heavy_cap: budget.heavy_cap,
        min_ram_available_percent: budget.reserve_ram_percent,
        max_cpu_percent: policy.max_cpu,
        act_ram_percent: policy.act_ram,
        memory_policy: policy.memory_policy,
    }
}

/// Live agent-session cap for `LiveCap::Auto`: about 600 MB per session, two fifths of the
/// RAM on a personal machine and four fifths on a dedicated one, clamped to `2..=32`.
#[must_use]
pub fn auto_live_cap(facts: &HostFacts, profile: DeviceProfile) -> u32 {
    let (num, den) = match profile {
        DeviceProfile::Personal => (LIVE_CAP_PERSONAL_NUM, LIVE_CAP_DEN),
        DeviceProfile::Dedicated => (LIVE_CAP_DEDICATED_NUM, LIVE_CAP_DEN),
    };
    clamp_u32(
        ram_gib(facts).saturating_mul(num) / den,
        LIVE_CAP_MIN,
        LIVE_CAP_MAX,
    )
}

fn cpu_count(facts: &HostFacts) -> u32 {
    u32::from(facts.logical_cpus.max(1))
}

fn ram_gib(facts: &HostFacts) -> u32 {
    u32::try_from(facts.ram_total_bytes / BYTES_PER_GIB).unwrap_or(u32::MAX)
}

fn clamp_u32(value: u32, min: u32, max: u32) -> u32 {
    value.max(min).min(max)
}

fn background_threads(cpus: u32, div: u32, min: u16, max: u16) -> u16 {
    let raw = u16::try_from((cpus / div).max(1)).unwrap_or(u16::MAX);
    raw.max(min).min(max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::HostFacts;

    fn facts(cpus: u16, ram_gb: u64) -> HostFacts {
        HostFacts {
            logical_cpus: cpus,
            ram_total_bytes: ram_gb.saturating_mul(BYTES_PER_GIB),
            on_battery: None,
            has_battery: false,
            desktop_session: false,
            container: false,
        }
    }

    #[test]
    fn detect_profile_table() {
        let mut sample = facts(8, 16);
        assert_eq!(detect_profile(&sample), DeviceProfile::Dedicated);
        sample.has_battery = true;
        assert_eq!(detect_profile(&sample), DeviceProfile::Personal);
        sample.has_battery = false;
        sample.desktop_session = true;
        assert_eq!(detect_profile(&sample), DeviceProfile::Personal);
        sample.container = true;
        assert_eq!(detect_profile(&sample), DeviceProfile::Personal);
    }

    #[test]
    fn derive_budget_and_limits_table() {
        let cpus = [1_u16, 2, 8, 16, 64];
        let rams = [4_u64, 16, 64];
        for profile in [DeviceProfile::Dedicated, DeviceProfile::Personal] {
            for cpu in cpus {
                for ram in rams {
                    let host = facts(cpu, ram);
                    let budget = derive_budget(&host, profile, ProfileSource::Detected);
                    let limits = derived_limits(&budget, &host);
                    assert!(
                        limits.validate().is_ok(),
                        "invalid limits for {profile:?} {cpu} CPU {ram} GB: {limits:?}"
                    );
                    assert_eq!(budget.profile, profile);
                    assert_eq!(limits.heavy_cap, budget.heavy_cap);
                    assert_eq!(limits.min_ram_available_percent, budget.reserve_ram_percent);
                    match profile {
                        DeviceProfile::Dedicated => {
                            assert_eq!(budget.reserve_cpu_percent, 0);
                            assert_eq!(budget.reserve_ram_percent, 5);
                            assert_eq!(limits.max_cpu_percent, 97);
                            assert_eq!(limits.act_ram_percent, 97);
                            assert_eq!(limits.memory_policy, crate::ports::MemoryPolicy::Auto);
                            assert!((1..=8).contains(&budget.heavy_cap));
                            assert!(budget.background_threads >= 1);
                        }
                        DeviceProfile::Personal => {
                            assert_eq!(budget.reserve_cpu_percent, 25);
                            assert_eq!(budget.reserve_ram_percent, 20);
                            assert_eq!(limits.max_cpu_percent, 75);
                            assert_eq!(limits.act_ram_percent, 92);
                            assert_eq!(limits.memory_policy, crate::ports::MemoryPolicy::Ask);
                            assert!((1..=3).contains(&budget.heavy_cap));
                            assert!((1..=4).contains(&budget.background_threads));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn personal_eight_cpu_sixteen_gb_heavy_cap_is_one() {
        let host = facts(8, 16);
        let budget = derive_budget(&host, DeviceProfile::Personal, ProfileSource::Detected);
        assert_eq!(budget.heavy_cap, 1);
        assert_eq!(budget.background_threads, 2);
    }

    #[test]
    fn auto_live_cap_table() {
        let cases = [
            (DeviceProfile::Personal, 8, 3),
            (DeviceProfile::Personal, 16, 6),
            (DeviceProfile::Personal, 32, 12),
            (DeviceProfile::Personal, 2, 2),
            (DeviceProfile::Dedicated, 16, 12),
            (DeviceProfile::Dedicated, 128, 32),
        ];
        for (profile, ram, cap) in cases {
            assert_eq!(
                auto_live_cap(&facts(8, ram), profile),
                cap,
                "{profile:?} {ram} GB"
            );
        }
    }
}
