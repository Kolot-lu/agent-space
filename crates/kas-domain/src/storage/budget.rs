//! Budget for build output in agent worktrees. Pure rules, no I/O.

const GIB: u64 = 1 << 30;
const MIN_BUDGET: u64 = 20 * GIB;
const MAX_BUDGET: u64 = 100 * GIB;
const LOW_FREE_FLOOR: u64 = 15 * GIB;
const LOW_FREE_CEILING: u64 = 30 * GIB;

/// Default budget on a volume of `volume_total` bytes: 20 %, at least 20 GB, at most 100 GB.
#[must_use]
pub fn default_build_budget(volume_total: u64) -> u64 {
    (volume_total / 5).clamp(MIN_BUDGET, MAX_BUDGET)
}

/// Free bytes under which a volume counts as over budget: 10 % of it, at least 15 GB and at
/// most 30 GB.
#[must_use]
pub fn low_free_line(volume_total: u64) -> u64 {
    (volume_total / 10).clamp(LOW_FREE_FLOOR, LOW_FREE_CEILING)
}

/// Total build output to get down to once over `budget`: 80 % of it.
#[must_use]
pub fn build_total_target(budget: u64) -> u64 {
    budget / 5 * 4
}

/// Free bytes to reach once a volume is low, so usage is back under 80 % of the limit.
#[must_use]
pub fn free_target(volume_total: u64) -> u64 {
    let line = low_free_line(volume_total);
    line.saturating_add(line / 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_budget_is_a_fifth_within_bounds() {
        assert_eq!(default_build_budget(50 * GIB), 20 * GIB);
        assert_eq!(default_build_budget(300 * GIB), 60 * GIB);
        assert_eq!(default_build_budget(2000 * GIB), 100 * GIB);
    }

    #[test]
    fn low_line_is_a_tenth_within_bounds() {
        assert_eq!(low_free_line(100 * GIB), 15 * GIB);
        assert_eq!(low_free_line(200 * GIB), 20 * GIB);
        assert_eq!(low_free_line(1000 * GIB), 30 * GIB);
        assert_eq!(free_target(1000 * GIB), 30 * GIB + 30 * GIB / 4);
    }
}
