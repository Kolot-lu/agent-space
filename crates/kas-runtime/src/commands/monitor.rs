//! [`SystemMonitor`] backed by `sysinfo`.

use kas_app::{SystemLoad, SystemMonitor};
use std::sync::Mutex;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use time::OffsetDateTime;

/// Samples RAM, swap and global CPU via a long-lived [`System`].
///
/// Keeps one `System` behind a mutex and refreshes only memory + CPU so
/// [`sample`](SystemMonitor::sample) stays cheap enough for a ~2 s tick.
pub struct SysinfoMonitor {
    system: Mutex<System>,
    own_pid: Option<Pid>,
}

impl SysinfoMonitor {
    /// Creates a monitor and primes an initial CPU reading.
    ///
    /// # Errors
    /// Returns a message when `sysinfo` cannot initialize.
    pub fn new() -> Result<Self, crate::RuntimeError> {
        let mut system = super::sysinfo::new_system()?;
        system.refresh_memory();
        system.refresh_cpu_usage();
        Ok(Self {
            system: Mutex::new(system),
            own_pid: sysinfo::get_current_pid().ok(),
        })
    }
}

impl SystemMonitor for SysinfoMonitor {
    fn own_cpu_percent(&self) -> u8 {
        let Some(pid) = self.own_pid else {
            return 0;
        };
        let mut system = self
            .system
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[pid]),
            true,
            ProcessRefreshKind::nothing().with_cpu(),
        );
        let cpus = system.cpus().len().max(1);
        let Some(process) = system.process(pid) else {
            return 0;
        };
        // `cpu_usage` counts one busy core as 100; scale to the whole machine.
        clamp_percent(process.cpu_usage() / f32::from(u16::try_from(cpus).unwrap_or(u16::MAX)))
    }

    fn sample(&self) -> SystemLoad {
        let mut system = self
            .system
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        system.refresh_memory();
        system.refresh_cpu_usage();
        let ram_total_bytes = system.total_memory();
        let ram_available_bytes = system.available_memory();
        let ram_used_percent = used_percent(ram_total_bytes, ram_available_bytes);
        let swap_used_percent = percent_of(system.used_swap(), system.total_swap());
        let cpu_percent = clamp_percent(system.global_cpu_usage());
        SystemLoad {
            ram_used_percent,
            ram_total_bytes,
            ram_available_bytes,
            swap_used_percent,
            cpu_percent,
            sampled_at: OffsetDateTime::now_utc(),
        }
    }
}

/// Memory in real use as a percent of the total: what is not available to a new program.
///
/// `sysinfo`'s own "used" figure counts cache and other memory the system hands back on
/// demand as used on macOS, so a busy but healthy machine reads as nearly full. Taking the
/// total minus the available memory gives what the system itself reports as free (the
/// `memory_pressure` figure on macOS, `MemAvailable` on Linux).
fn used_percent(total: u64, available: u64) -> u8 {
    percent_of(total.saturating_sub(available), total)
}

fn percent_of(used: u64, total: u64) -> u8 {
    if total == 0 {
        return 0;
    }
    let pct = used.saturating_mul(100) / total;
    u8::try_from(pct.min(100)).unwrap_or(100)
}

fn clamp_percent(value: f32) -> u8 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    if value >= 100.0 {
        return 100;
    }
    // `value` is in (0, 100); truncate toward zero for a stable u8 percent.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    {
        value as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1 << 30;

    #[test]
    fn memory_the_system_can_hand_back_is_not_counted_as_used() {
        // 16 GiB machine with 9 GiB available (free, cache, inactive): 7 GiB, 43 %, in use,
        // however much `used_memory` reports.
        assert_eq!(used_percent(16 * GIB, 9 * GIB), 43);
    }

    #[test]
    fn edges_of_the_formula() {
        assert_eq!(used_percent(0, 0), 0);
        assert_eq!(used_percent(16 * GIB, 16 * GIB), 0);
        assert_eq!(used_percent(16 * GIB, 0), 100);
        // A sample can report more available than total for a moment.
        assert_eq!(used_percent(16 * GIB, 17 * GIB), 0);
    }

    #[test]
    fn a_real_sample_agrees_with_its_own_available_memory() {
        let load = SysinfoMonitor::new().expect("monitor").sample();
        let available = load.available_ram_percent();
        // Both are rounded down, so they add up to 99 or 100.
        let sum = u16::from(load.ram_used_percent) + u16::from(available);
        assert!(
            (99..=100).contains(&sum),
            "used {} available {available}",
            load.ram_used_percent
        );
    }
}
