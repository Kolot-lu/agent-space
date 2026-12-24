//! Pure disk-space level with warn/pause hysteresis.

use super::profile_table::{BYTES_PER_GIB, DISK_RESUME_GIB, DISK_RESUME_POINTS, disk_policy_for};
use crate::ports::DeviceProfile;

/// Free-space severity for one volume.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskLevel {
    /// Above the warn line (after hysteresis).
    Ok,
    /// Below the warn line; coordinators are notified.
    Warn,
    /// Below the pause line; new worktrees and heavy commands wait.
    Pause,
}

/// Maps free/total bytes and the previous level onto [`DiskLevel`].
///
/// A line is crossed when free space is below the **smaller** of the profile
/// percent of the volume and the GiB floor, so big disks use the floor and small
/// disks the percent. Leaving a level needs [`DISK_RESUME_POINTS`] and
/// [`DISK_RESUME_GIB`] of extra headroom on the same rule. Unknown volumes
/// (`total == 0`) stay [`DiskLevel::Ok`].
#[must_use]
pub(crate) fn disk_level(
    profile: DeviceProfile,
    free: u64,
    total: u64,
    previous: DiskLevel,
) -> DiskLevel {
    if total == 0 {
        return DiskLevel::Ok;
    }
    let policy = disk_policy_for(profile);
    match previous {
        DiskLevel::Ok => enter_from_ok(free, total, &policy),
        DiskLevel::Warn | DiskLevel::Pause => hold_or_recover(free, total, &policy, previous),
    }
}

/// Free-space percent in `0..=100`. Returns `0` when `total` is 0.
#[must_use]
pub(crate) fn disk_free_percent(free: u64, total: u64) -> u8 {
    if total == 0 {
        return 0;
    }
    let pct = free.saturating_mul(100) / total;
    u8::try_from(pct.min(100)).unwrap_or(100)
}

fn enter_from_ok(free: u64, total: u64, policy: &super::profile_table::DiskPolicy) -> DiskLevel {
    if below(free, total, policy.pause_percent, policy.pause_bytes) {
        DiskLevel::Pause
    } else if below(free, total, policy.warn_percent, policy.warn_bytes) {
        DiskLevel::Warn
    } else {
        DiskLevel::Ok
    }
}

fn hold_or_recover(
    free: u64,
    total: u64,
    policy: &super::profile_table::DiskPolicy,
    previous: DiskLevel,
) -> DiskLevel {
    let pause = match previous {
        DiskLevel::Pause => !left_line(free, total, policy.pause_percent, policy.pause_bytes),
        _ => below(free, total, policy.pause_percent, policy.pause_bytes),
    };
    if pause {
        DiskLevel::Pause
    } else if left_line(free, total, policy.warn_percent, policy.warn_bytes) {
        DiskLevel::Ok
    } else {
        DiskLevel::Warn
    }
}

fn below(free: u64, total: u64, percent: u8, floor: u64) -> bool {
    free < line_bytes(total, percent, floor)
}

fn left_line(free: u64, total: u64, percent: u8, floor: u64) -> bool {
    free >= resume_bytes(total, percent, floor)
}

/// Free bytes under which a line is crossed: `min(percent of total, floor)`.
fn line_bytes(total: u64, percent: u8, floor: u64) -> u64 {
    percent_bytes(total, percent).min(floor)
}

/// Free bytes needed to leave a line again (hysteresis on the same min rule).
fn resume_bytes(total: u64, percent: u8, floor: u64) -> u64 {
    line_bytes(
        total,
        percent.saturating_add(DISK_RESUME_POINTS),
        floor.saturating_add(DISK_RESUME_GIB.saturating_mul(BYTES_PER_GIB)),
    )
}

fn percent_bytes(total: u64, percent: u8) -> u64 {
    let bytes = u128::from(total) * u128::from(percent) / 100;
    u64::try_from(bytes).unwrap_or(u64::MAX)
}

/// Free bytes the volume needs before it leaves `level`; `0` for [`DiskLevel::Ok`].
#[must_use]
pub(crate) fn disk_needed_bytes(profile: DeviceProfile, level: DiskLevel, total: u64) -> u64 {
    let policy = disk_policy_for(profile);
    match level {
        DiskLevel::Ok => 0,
        DiskLevel::Warn => resume_bytes(total, policy.warn_percent, policy.warn_bytes),
        DiskLevel::Pause => resume_bytes(total, policy.pause_percent, policy.pause_bytes),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1 << 30;

    fn level(
        profile: DeviceProfile,
        free_gib: u64,
        total_gib: u64,
        previous: DiskLevel,
    ) -> DiskLevel {
        disk_level(
            profile,
            free_gib.saturating_mul(GIB),
            total_gib.saturating_mul(GIB),
            previous,
        )
    }

    #[test]
    fn small_volumes_use_the_percent_line() {
        let ok = DiskLevel::Ok;
        assert_eq!(level(DeviceProfile::Dedicated, 12, 50, ok), DiskLevel::Ok);
        assert_eq!(level(DeviceProfile::Dedicated, 6, 50, ok), DiskLevel::Ok);
        assert_eq!(level(DeviceProfile::Dedicated, 4, 50, ok), DiskLevel::Warn);
        assert_eq!(level(DeviceProfile::Dedicated, 2, 50, ok), DiskLevel::Pause);
        assert_eq!(level(DeviceProfile::Personal, 16, 64, ok), DiskLevel::Ok);
        assert_eq!(level(DeviceProfile::Personal, 9, 64, ok), DiskLevel::Warn);
        assert_eq!(level(DeviceProfile::Personal, 6, 64, ok), DiskLevel::Pause);
    }

    #[test]
    fn big_volumes_use_the_gib_floor() {
        let ok = DiskLevel::Ok;
        assert_eq!(level(DeviceProfile::Personal, 30, 460, ok), DiskLevel::Ok);
        assert_eq!(level(DeviceProfile::Personal, 21, 460, ok), DiskLevel::Ok);
        assert_eq!(level(DeviceProfile::Personal, 15, 460, ok), DiskLevel::Warn);
        assert_eq!(level(DeviceProfile::Personal, 9, 460, ok), DiskLevel::Pause);
        assert_eq!(level(DeviceProfile::Dedicated, 12, 200, ok), DiskLevel::Ok);
        assert_eq!(level(DeviceProfile::Dedicated, 9, 200, ok), DiskLevel::Warn);
    }

    #[test]
    fn hysteresis_holds_until_resume_headroom() {
        use DiskLevel::{Ok, Pause, Warn};
        assert_eq!(level(DeviceProfile::Dedicated, 4, 50, Pause), Pause);
        assert_eq!(level(DeviceProfile::Dedicated, 6, 50, Pause), Warn);
        assert_eq!(level(DeviceProfile::Dedicated, 7, 50, Warn), Warn);
        assert_eq!(level(DeviceProfile::Dedicated, 8, 50, Warn), Ok);
        assert_eq!(level(DeviceProfile::Personal, 12, 100, Pause), Pause);
        assert_eq!(level(DeviceProfile::Personal, 15, 100, Pause), Warn);
        assert_eq!(level(DeviceProfile::Personal, 19, 100, Warn), Warn);
        assert_eq!(level(DeviceProfile::Personal, 20, 100, Warn), Ok);
        assert_eq!(level(DeviceProfile::Personal, 24, 460, Warn), Warn);
        assert_eq!(level(DeviceProfile::Personal, 25, 460, Warn), Ok);
    }

    #[test]
    fn needed_bytes_follow_the_same_rule() {
        let personal = DeviceProfile::Personal;
        let needed = |level, total_gib: u64| disk_needed_bytes(personal, level, total_gib * GIB);
        assert_eq!(needed(DiskLevel::Ok, 460), 0);
        assert_eq!(needed(DiskLevel::Pause, 460), 15 * GIB);
        assert_eq!(needed(DiskLevel::Warn, 460), 25 * GIB);
        assert_eq!(needed(DiskLevel::Pause, 64), 64 * GIB * 15 / 100);
    }

    #[test]
    fn unknown_volume_stays_ok() {
        assert_eq!(
            disk_level(DeviceProfile::Personal, 0, 0, DiskLevel::Pause),
            DiskLevel::Ok
        );
        assert_eq!(disk_free_percent(5, 0), 0);
        assert_eq!(disk_free_percent(4, 100), 4);
    }
}
