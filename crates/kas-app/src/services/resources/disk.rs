//! Pure disk-space level with warn/pause hysteresis.

use super::profile_table::{DISK_RESUME_GIB, DISK_RESUME_POINTS, disk_policy_for};
use crate::ports::DeviceProfile;

/// Free-space severity for one volume.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DiskLevel {
    /// Above the warn line (after hysteresis).
    Ok,
    /// Below the warn line; coordinators are notified.
    Warn,
    /// Below the pause line; new worktrees and heavy commands wait.
    Pause,
}

/// Maps free/total bytes and the previous level onto [`DiskLevel`].
///
/// Warn and pause trigger when free space is below the profile percent **or** the
/// GiB floor. Leaving either level needs [`DISK_RESUME_POINTS`] and
/// [`DISK_RESUME_GIB`] of extra headroom. Unknown volumes (`total == 0`) stay [`DiskLevel::Ok`].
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
    disk_free_percent(free, total) < percent || free < floor
}

fn left_line(free: u64, total: u64, percent: u8, floor: u64) -> bool {
    let resume_percent = percent.saturating_add(DISK_RESUME_POINTS);
    let resume_bytes = floor.saturating_add(DISK_RESUME_GIB.saturating_mul(1 << 30));
    disk_free_percent(free, total) >= resume_percent && free >= resume_bytes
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
    fn dedicated_and_personal_enter_warn_and_pause() {
        assert_eq!(
            level(DeviceProfile::Dedicated, 12, 50, DiskLevel::Ok),
            DiskLevel::Ok
        );
        assert_eq!(
            level(DeviceProfile::Dedicated, 6, 50, DiskLevel::Ok),
            DiskLevel::Warn
        );
        assert_eq!(
            level(DeviceProfile::Dedicated, 4, 50, DiskLevel::Ok),
            DiskLevel::Pause
        );
        assert_eq!(
            level(DeviceProfile::Dedicated, 12, 200, DiskLevel::Ok),
            DiskLevel::Warn
        );
        assert_eq!(
            level(DeviceProfile::Personal, 18, 100, DiskLevel::Ok),
            DiskLevel::Warn
        );
        assert_eq!(
            level(DeviceProfile::Personal, 9, 100, DiskLevel::Ok),
            DiskLevel::Pause
        );
        assert_eq!(
            level(DeviceProfile::Personal, 16, 80, DiskLevel::Ok),
            DiskLevel::Warn
        );
    }

    #[test]
    fn hysteresis_holds_until_resume_headroom() {
        assert_eq!(
            level(DeviceProfile::Dedicated, 7, 50, DiskLevel::Pause),
            DiskLevel::Pause
        );
        assert_eq!(
            level(DeviceProfile::Dedicated, 10, 50, DiskLevel::Pause),
            DiskLevel::Warn
        );
        assert_eq!(
            level(DeviceProfile::Dedicated, 12, 50, DiskLevel::Warn),
            DiskLevel::Warn
        );
        assert_eq!(
            level(DeviceProfile::Dedicated, 15, 50, DiskLevel::Warn),
            DiskLevel::Ok
        );
        assert_eq!(
            level(DeviceProfile::Personal, 12, 100, DiskLevel::Pause),
            DiskLevel::Pause
        );
        assert_eq!(
            level(DeviceProfile::Personal, 15, 100, DiskLevel::Pause),
            DiskLevel::Warn
        );
        assert_eq!(
            level(DeviceProfile::Personal, 24, 100, DiskLevel::Warn),
            DiskLevel::Warn
        );
        assert_eq!(
            level(DeviceProfile::Personal, 25, 100, DiskLevel::Warn),
            DiskLevel::Ok
        );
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
