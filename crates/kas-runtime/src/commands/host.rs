//! [`HostProbe`] backed by `sysinfo`, battery caches and platform session hints.

use kas_app::{HostFacts, HostProbe};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use sysinfo::{CpuRefreshKind, System};

/// Battery samples stay valid this long so [`HostProbe::facts`] stays cheap.
const BATTERY_CACHE: Duration = Duration::from_secs(30);

/// Samples CPU, RAM, battery, desktop session and container hints.
pub struct SysinfoHostProbe {
    system: Mutex<System>,
    battery: Mutex<Option<CachedBattery>>,
}

struct CachedBattery {
    at: Instant,
    on_battery: Option<bool>,
    has_battery: bool,
}

impl SysinfoHostProbe {
    /// Creates a probe and primes CPU / memory readings.
    ///
    /// # Errors
    /// Returns a message when `sysinfo` cannot initialize.
    pub fn new() -> Result<Self, crate::RuntimeError> {
        let mut system = System::new().map_err(|source| {
            crate::RuntimeError::message(format!("sysinfo System::new failed: {source}"))
        })?;
        system.refresh_memory();
        system.refresh_cpu_list(CpuRefreshKind::nothing());
        Ok(Self {
            system: Mutex::new(system),
            battery: Mutex::new(None),
        })
    }

    fn battery_state(&self) -> (Option<bool>, bool) {
        let mut cache = self
            .battery
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(cached) = cache.as_ref()
            && cached.at.elapsed() < BATTERY_CACHE
        {
            return (cached.on_battery, cached.has_battery);
        }
        let (on_battery, has_battery) = read_battery();
        *cache = Some(CachedBattery {
            at: Instant::now(),
            on_battery,
            has_battery,
        });
        (on_battery, has_battery)
    }
}

impl HostProbe for SysinfoHostProbe {
    fn facts(&self) -> HostFacts {
        let mut system = self
            .system
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        system.refresh_memory();
        if system.cpus().is_empty() {
            system.refresh_cpu_list(CpuRefreshKind::nothing());
        }
        let logical_cpus = u16::try_from(system.cpus().len().max(1)).unwrap_or(u16::MAX);
        let ram_total_bytes = system.total_memory();
        drop(system);
        let (on_battery, has_battery) = self.battery_state();
        HostFacts {
            logical_cpus,
            ram_total_bytes,
            on_battery,
            has_battery,
            desktop_session: desktop_session(),
            container: container_hint(),
        }
    }
}

fn read_battery() -> (Option<bool>, bool) {
    #[cfg(target_os = "macos")]
    {
        macos_battery()
    }
    #[cfg(target_os = "linux")]
    {
        linux_battery()
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        (None, false)
    }
}

#[cfg(target_os = "macos")]
fn macos_battery() -> (Option<bool>, bool) {
    let output = std::process::Command::new("pmset")
        .args(["-g", "batt"])
        .output();
    match output {
        Ok(out) if out.status.success() => parse_pmset_batt(&String::from_utf8_lossy(&out.stdout)),
        _ => (None, false),
    }
}

#[cfg(target_os = "linux")]
fn linux_battery() -> (Option<bool>, bool) {
    parse_linux_power_supplies(&read_linux_supplies())
}

#[cfg(target_os = "linux")]
fn read_linux_supplies() -> Vec<(String, String)> {
    let Ok(entries) = std::fs::read_dir("/sys/class/power_supply") else {
        return Vec::new();
    };
    let mut supplies = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let kind = read_trimmed(path.join("type"));
        let status = read_trimmed(path.join("status"));
        if let (Some(kind), Some(status)) = (kind, status) {
            supplies.push((kind, status));
        }
    }
    supplies
}

#[cfg(target_os = "linux")]
fn read_trimmed(path: impl AsRef<Path>) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|text| text.trim().to_owned())
}

/// Parses `pmset -g batt` output into `(on_battery, has_battery)`.
#[cfg(any(test, target_os = "macos"))]
#[must_use]
fn parse_pmset_batt(text: &str) -> (Option<bool>, bool) {
    let has_battery = text.contains("InternalBattery") || text.contains("Battery Power");
    if !has_battery {
        return (None, false);
    }
    if text.contains("Battery Power") {
        (Some(true), true)
    } else {
        (Some(false), true)
    }
}

/// Parses Linux `power_supply` `(type, status)` pairs.
#[cfg(any(test, target_os = "linux"))]
#[must_use]
fn parse_linux_power_supplies(supplies: &[(String, String)]) -> (Option<bool>, bool) {
    let batteries: Vec<&str> = supplies
        .iter()
        .filter(|(kind, _)| kind.eq_ignore_ascii_case("Battery"))
        .map(|(_, status)| status.as_str())
        .collect();
    if batteries.is_empty() {
        return (None, false);
    }
    let discharging = batteries
        .iter()
        .any(|status| status.eq_ignore_ascii_case("Discharging"));
    (Some(discharging), true)
}

/// True when a cgroup path names Docker, containerd or kubepods.
#[cfg(any(test, target_os = "linux"))]
#[must_use]
fn parse_cgroup_container(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("docker") || lower.contains("containerd") || lower.contains("kubepods")
}

fn desktop_session() -> bool {
    #[cfg(any(target_os = "macos", windows))]
    {
        true
    }
    #[cfg(target_os = "linux")]
    {
        linux_desktop_session(
            std::env::var("XDG_SESSION_TYPE").ok().as_deref(),
            std::env::var("DISPLAY").ok().as_deref(),
            std::env::var("WAYLAND_DISPLAY").ok().as_deref(),
        )
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    {
        false
    }
}

/// Linux graphical session: `XDG_SESSION_TYPE` x11/wayland, or `DISPLAY` / `WAYLAND_DISPLAY`.
#[cfg(any(test, target_os = "linux"))]
#[must_use]
fn linux_desktop_session(
    session_type: Option<&str>,
    display: Option<&str>,
    wayland: Option<&str>,
) -> bool {
    matches!(session_type, Some("x11" | "wayland"))
        || display.is_some_and(|value| !value.is_empty())
        || wayland.is_some_and(|value| !value.is_empty())
}

fn container_hint() -> bool {
    #[cfg(target_os = "linux")]
    {
        if Path::new("/.dockerenv").exists() {
            return true;
        }
        std::fs::read_to_string("/proc/1/cgroup")
            .ok()
            .is_some_and(|text| parse_cgroup_container(&text))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = Path::new("/");
        false
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    #[test]
    fn pmset_ac_battery_and_none() {
        let ac = "Now drawing from 'AC Power'\n \
             -InternalBattery-0 (id=1)\t100%; charged; 0:00 remaining present: true\n";
        assert_eq!(parse_pmset_batt(ac), (Some(false), true));
        let batt = "Now drawing from 'Battery Power'\n \
             -InternalBattery-0 (id=1)\t76%; discharging; 4:12 remaining present: true\n";
        assert_eq!(parse_pmset_batt(batt), (Some(true), true));
        let none = "Now drawing from 'AC Power'\n";
        assert_eq!(parse_pmset_batt(none), (None, false));
    }

    #[test]
    fn linux_power_supply_samples() {
        assert_eq!(parse_linux_power_supplies(&[]), (None, false));
        let charging = vec![
            ("Mains".to_owned(), "Unknown".to_owned()),
            ("Battery".to_owned(), "Charging".to_owned()),
        ];
        assert_eq!(parse_linux_power_supplies(&charging), (Some(false), true));
        let discharging = vec![("Battery".to_owned(), "Discharging".to_owned())];
        assert_eq!(parse_linux_power_supplies(&discharging), (Some(true), true));
    }

    #[test]
    fn cgroup_container_hints() {
        assert!(parse_cgroup_container("12:memory:/docker/abc"));
        assert!(parse_cgroup_container(
            "0::/system.slice/containerd.service"
        ));
        assert!(parse_cgroup_container("11:devices:/kubepods/besteffort"));
        assert!(!parse_cgroup_container("0::/user.slice/user-1000.slice"));
    }

    #[test]
    fn linux_desktop_session_hints() {
        assert!(linux_desktop_session(Some("wayland"), None, None));
        assert!(linux_desktop_session(Some("x11"), None, None));
        assert!(linux_desktop_session(None, Some(":0"), None));
        assert!(linux_desktop_session(None, None, Some("wayland-0")));
        assert!(!linux_desktop_session(Some("tty"), None, None));
        assert!(!linux_desktop_session(None, Some(""), None));
    }
}
