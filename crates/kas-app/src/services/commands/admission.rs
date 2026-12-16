//! Pure heavy-command admission rule.

use crate::ports::SystemLoad;
use kas_domain::QueueReason;

/// Per-device admission settings (Settings › Commands later).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandLimits {
    /// Max concurrent heavy commands (default 2).
    pub heavy_cap: u32,
    /// Start heavy only if available RAM percent is at least this (default 15).
    pub min_ram_available_percent: u8,
    /// Start heavy only if CPU percent is at most this (default 90).
    pub max_cpu_percent: u8,
}

impl Default for CommandLimits {
    fn default() -> Self {
        Self {
            heavy_cap: 2,
            min_ram_available_percent: 15,
            max_cpu_percent: 90,
        }
    }
}

/// Pure admission rule. Reasons are checked in order: `HeavyCap`, then `Memory`, then `Load`.
pub fn admit(
    load: &SystemLoad,
    running_heavy: u32,
    limits: &CommandLimits,
) -> Result<(), QueueReason> {
    if running_heavy >= limits.heavy_cap {
        return Err(QueueReason::HeavyCap {
            running: running_heavy,
            cap: limits.heavy_cap,
        });
    }
    if available_ram_percent(load) < limits.min_ram_available_percent {
        return Err(QueueReason::Memory {
            used_percent: load.ram_used_percent,
        });
    }
    if load.cpu_percent > limits.max_cpu_percent {
        return Err(QueueReason::Load {
            load_percent: load.cpu_percent,
        });
    }
    Ok(())
}

/// Available RAM as a percentage of total. Uses the available byte count (which counts reclaimable
/// caches as free); falls back to `100 - used` when the total is unknown.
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
    use time::OffsetDateTime;

    fn load(ram_used: u8, cpu: u8) -> SystemLoad {
        SystemLoad {
            ram_used_percent: ram_used,
            ram_total_bytes: 100 * 160 * 1024 * 1024,
            ram_available_bytes: u64::from(100u8.saturating_sub(ram_used)) * 160 * 1024 * 1024,
            swap_used_percent: 0,
            cpu_percent: cpu,
            sampled_at: OffsetDateTime::UNIX_EPOCH,
        }
    }

    #[test]
    fn admit_table() {
        let limits = CommandLimits::default();
        let cases: &[(SystemLoad, u32, Result<(), QueueReason>)] = &[
            (
                load(50, 40),
                2,
                Err(QueueReason::HeavyCap { running: 2, cap: 2 }),
            ),
            (
                load(90, 40),
                0,
                Err(QueueReason::Memory { used_percent: 90 }),
            ),
            (load(50, 95), 0, Err(QueueReason::Load { load_percent: 95 })),
            (load(50, 40), 1, Ok(())),
            (
                load(90, 95),
                2,
                Err(QueueReason::HeavyCap { running: 2, cap: 2 }),
            ),
            (
                load(90, 95),
                0,
                Err(QueueReason::Memory { used_percent: 90 }),
            ),
            (load(50, 90), 0, Ok(())),
            (load(85, 40), 0, Ok(())),
            (
                load(86, 40),
                0,
                Err(QueueReason::Memory { used_percent: 86 }),
            ),
        ];
        for (sample, running, expected) in cases {
            assert_eq!(admit(sample, *running, &limits), *expected);
        }
    }

    #[test]
    fn reclaimable_cache_counts_as_available() {
        let mut sample = load(95, 40);
        sample.ram_available_bytes = sample.ram_total_bytes / 2;
        assert_eq!(admit(&sample, 0, &CommandLimits::default()), Ok(()));
        sample.ram_total_bytes = 0;
        assert_eq!(
            admit(&sample, 0, &CommandLimits::default()),
            Err(QueueReason::Memory { used_percent: 95 })
        );
    }
}
