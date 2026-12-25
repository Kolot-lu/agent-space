//! Device-profile constants used by budget and derived command limits.

use crate::ports::{DeviceProfile, MemoryPolicy};

/// Dedicated: divisor for `min(cpus / n, ram_gb / n)`.
pub(super) const DEDICATED_HEAVY_DIV: u32 = 4;
/// Dedicated heavy-cap floor and ceiling.
pub(super) const DEDICATED_HEAVY_MIN: u32 = 1;
/// Dedicated heavy-cap ceiling.
pub(super) const DEDICATED_HEAVY_MAX: u32 = 8;
/// Dedicated background thread divisor (`max(1, cpus / n)`).
pub(super) const DEDICATED_BG_DIV: u32 = 2;
/// Dedicated CPU reserve.
pub(super) const DEDICATED_RESERVE_CPU: u8 = 0;
/// Dedicated RAM reserve (`min_ram_available_percent`).
pub(super) const DEDICATED_RESERVE_RAM: u8 = 5;
/// Dedicated `max_cpu_percent`.
pub(super) const DEDICATED_MAX_CPU: u8 = 97;
/// Dedicated `act_ram_percent`.
pub(super) const DEDICATED_ACT_RAM: u8 = 97;
/// Dedicated memory policy.
pub(super) const DEDICATED_MEMORY_POLICY: MemoryPolicy = MemoryPolicy::Auto;

/// Personal: CPU divisor for heavy cap (`cpus / n`).
pub(super) const PERSONAL_HEAVY_CPU_DIV: u32 = 6;
/// Personal: RAM divisor for heavy cap (`ram_gb / n`).
pub(super) const PERSONAL_HEAVY_RAM_DIV: u32 = 8;
/// Personal heavy-cap floor.
pub(super) const PERSONAL_HEAVY_MIN: u32 = 1;
/// Personal heavy-cap ceiling.
pub(super) const PERSONAL_HEAVY_MAX: u32 = 3;
/// Personal background thread divisor.
pub(super) const PERSONAL_BG_DIV: u32 = 4;
/// Personal background thread floor.
pub(super) const PERSONAL_BG_MIN: u16 = 1;
/// Personal background thread ceiling.
pub(super) const PERSONAL_BG_MAX: u16 = 4;
/// Personal CPU reserve.
pub(super) const PERSONAL_RESERVE_CPU: u8 = 25;
/// Personal RAM reserve (`min_ram_available_percent`).
pub(super) const PERSONAL_RESERVE_RAM: u8 = 20;
/// Personal `act_ram_percent`.
pub(super) const PERSONAL_ACT_RAM: u8 = 92;
/// Personal memory policy.
pub(super) const PERSONAL_MEMORY_POLICY: MemoryPolicy = MemoryPolicy::Ask;

/// CPU pause margin subtracted with the reserve (`100 − reserve − margin`).
pub(super) const CPU_PAUSE_MARGIN: u8 = 10;
/// Extra CPU headroom required to resume after a pause.
pub(super) const CPU_RESUME_HEADROOM: u8 = 15;
/// RAM pause margin added to the reserve.
pub(super) const RAM_PAUSE_MARGIN: u8 = 10;
/// Extra RAM headroom required to resume after a pause.
pub(super) const RAM_RESUME_HEADROOM: u8 = 10;

/// Auto live-session cap: numerator on a personal machine (`ram_gib × num / den`).
pub(super) const LIVE_CAP_PERSONAL_NUM: u32 = 2;
/// Auto live-session cap: numerator on a dedicated machine.
pub(super) const LIVE_CAP_DEDICATED_NUM: u32 = 4;
/// Auto live-session cap: denominator.
pub(super) const LIVE_CAP_DEN: u32 = 5;
/// Auto live-session cap floor.
pub(super) const LIVE_CAP_MIN: u32 = 2;
/// Auto live-session cap ceiling.
pub(super) const LIVE_CAP_MAX: u32 = 32;

/// Bytes in one GiB.
pub(super) const BYTES_PER_GIB: u64 = 1 << 30;

/// Extra free-space headroom (percentage points) required to leave warn or pause.
pub(super) const DISK_RESUME_POINTS: u8 = 5;
/// Extra free-space headroom (GiB) required to leave warn or pause.
pub(super) const DISK_RESUME_GIB: u64 = 5;

/// Dedicated: warn when free space is below this percent.
pub(super) const DEDICATED_DISK_WARN_PERCENT: u8 = 10;
/// Dedicated: warn when free space is below this many GiB.
pub(super) const DEDICATED_DISK_WARN_GIB: u64 = 10;
/// Dedicated: pause when free space is below this percent.
pub(super) const DEDICATED_DISK_PAUSE_PERCENT: u8 = 5;
/// Dedicated: pause when free space is below this many GiB.
pub(super) const DEDICATED_DISK_PAUSE_GIB: u64 = 5;

/// Personal: warn when free space is below this percent.
pub(super) const PERSONAL_DISK_WARN_PERCENT: u8 = 15;
/// Personal: warn when free space is below this many GiB.
pub(super) const PERSONAL_DISK_WARN_GIB: u64 = 20;
/// Personal: pause when free space is below this percent.
pub(super) const PERSONAL_DISK_PAUSE_PERCENT: u8 = 10;
/// Personal: pause when free space is below this many GiB.
pub(super) const PERSONAL_DISK_PAUSE_GIB: u64 = 10;

/// Disk warn/pause lines for one device profile.
pub(super) struct DiskPolicy {
    pub(super) warn_percent: u8,
    pub(super) warn_bytes: u64,
    pub(super) pause_percent: u8,
    pub(super) pause_bytes: u64,
}

/// Returns disk thresholds for `profile`.
#[must_use]
pub(super) fn disk_policy_for(profile: DeviceProfile) -> DiskPolicy {
    match profile {
        DeviceProfile::Dedicated => DiskPolicy {
            warn_percent: DEDICATED_DISK_WARN_PERCENT,
            warn_bytes: DEDICATED_DISK_WARN_GIB.saturating_mul(BYTES_PER_GIB),
            pause_percent: DEDICATED_DISK_PAUSE_PERCENT,
            pause_bytes: DEDICATED_DISK_PAUSE_GIB.saturating_mul(BYTES_PER_GIB),
        },
        DeviceProfile::Personal => DiskPolicy {
            warn_percent: PERSONAL_DISK_WARN_PERCENT,
            warn_bytes: PERSONAL_DISK_WARN_GIB.saturating_mul(BYTES_PER_GIB),
            pause_percent: PERSONAL_DISK_PAUSE_PERCENT,
            pause_bytes: PERSONAL_DISK_PAUSE_GIB.saturating_mul(BYTES_PER_GIB),
        },
    }
}

/// Per-profile numeric policy used by [`super::derive_budget`] and [`super::derived_limits`].
pub(super) struct ProfilePolicy {
    pub(super) heavy_cpu_div: u32,
    pub(super) heavy_ram_div: u32,
    pub(super) heavy_min: u32,
    pub(super) heavy_max: u32,
    pub(super) bg_div: u32,
    pub(super) bg_min: u16,
    pub(super) bg_max: u16,
    pub(super) reserve_cpu: u8,
    pub(super) reserve_ram: u8,
    pub(super) max_cpu: u8,
    pub(super) act_ram: u8,
    pub(super) memory_policy: MemoryPolicy,
}

/// Returns the constant table row for `profile`.
#[must_use]
pub(super) fn policy_for(profile: DeviceProfile) -> ProfilePolicy {
    match profile {
        DeviceProfile::Dedicated => ProfilePolicy {
            heavy_cpu_div: DEDICATED_HEAVY_DIV,
            heavy_ram_div: DEDICATED_HEAVY_DIV,
            heavy_min: DEDICATED_HEAVY_MIN,
            heavy_max: DEDICATED_HEAVY_MAX,
            bg_div: DEDICATED_BG_DIV,
            bg_min: 1,
            bg_max: u16::MAX,
            reserve_cpu: DEDICATED_RESERVE_CPU,
            reserve_ram: DEDICATED_RESERVE_RAM,
            max_cpu: DEDICATED_MAX_CPU,
            act_ram: DEDICATED_ACT_RAM,
            memory_policy: DEDICATED_MEMORY_POLICY,
        },
        DeviceProfile::Personal => ProfilePolicy {
            heavy_cpu_div: PERSONAL_HEAVY_CPU_DIV,
            heavy_ram_div: PERSONAL_HEAVY_RAM_DIV,
            heavy_min: PERSONAL_HEAVY_MIN,
            heavy_max: PERSONAL_HEAVY_MAX,
            bg_div: PERSONAL_BG_DIV,
            bg_min: PERSONAL_BG_MIN,
            bg_max: PERSONAL_BG_MAX,
            reserve_cpu: PERSONAL_RESERVE_CPU,
            reserve_ram: PERSONAL_RESERVE_RAM,
            max_cpu: 100u8.saturating_sub(PERSONAL_RESERVE_CPU),
            act_ram: PERSONAL_ACT_RAM,
            memory_policy: PERSONAL_MEMORY_POLICY,
        },
    }
}

/// Fast indexing: threads are `cpus / n`, capped by [`FAST_INDEX_MAX_THREADS`].
pub(super) const FAST_INDEX_CPU_DIV: u16 = 2;
/// Fast indexing thread ceiling.
pub(super) const FAST_INDEX_MAX_THREADS: u16 = 8;
/// Fast indexing needs CPU use by other programs below this percent (instant and one-minute mean).
pub(super) const FAST_INDEX_MAX_OTHER_CPU: u8 = 30;
/// Fast indexing needs at least this percent of RAM available.
pub(super) const FAST_INDEX_MIN_RAM_AVAILABLE: u8 = 40;
/// Fast indexing needs swap use below this percent.
pub(super) const FAST_INDEX_MAX_SWAP: u8 = 25;
