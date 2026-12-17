//! Pure memory-guard decision (warn crossing + optional auto-kill).

use crate::ports::{CommandLimits, MemoryPolicy, SystemLoad};
use kas_domain::CommandId;
use time::{Duration, OffsetDateTime};

/// Cool-down between automatic guard kills.
pub(super) const KILL_COOLDOWN: Duration = Duration::seconds(15);

/// Crossing / cool-down state kept on the command service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardState {
    /// When true, the next upward crossing of the warn threshold posts one note.
    pub warn_armed: bool,
    /// Instant of the last auto-kill, if any.
    pub last_kill_at: Option<OffsetDateTime>,
}

impl Default for GuardState {
    fn default() -> Self {
        Self {
            warn_armed: true,
            last_kill_at: None,
        }
    }
}

/// Outcome of one [`guard_decision`] evaluation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardOutcome {
    /// Post a warn note (once per upward crossing).
    pub warn: bool,
    /// Kill this running heavy command when policy is Auto.
    pub kill: Option<CommandId>,
    /// State to store for the next tick.
    pub next: GuardState,
}

/// Pure memory-guard rule evaluated on every load sample.
///
/// `running_heavy` must already exclude [`kas_domain::CommandOrigin::Observed`] runs.
/// A sharp jump past both thresholds can set `warn` and `kill` together.
#[must_use]
pub fn guard_decision(
    load: &SystemLoad,
    limits: &CommandLimits,
    running_heavy: &[(CommandId, OffsetDateTime)],
    state: &GuardState,
    now: OffsetDateTime,
) -> GuardOutcome {
    let warn_threshold = limits.warn_ram_percent();
    let mut next = state.clone();
    if load.ram_used_percent <= warn_threshold.saturating_sub(5) {
        next.warn_armed = true;
    }
    let warn = state.warn_armed && load.ram_used_percent >= warn_threshold;
    if warn {
        next.warn_armed = false;
    }
    let kill = pick_kill(load, limits, running_heavy, state, now);
    if kill.is_some() {
        next.last_kill_at = Some(now);
    }
    GuardOutcome { warn, kill, next }
}

fn pick_kill(
    load: &SystemLoad,
    limits: &CommandLimits,
    running_heavy: &[(CommandId, OffsetDateTime)],
    state: &GuardState,
    now: OffsetDateTime,
) -> Option<CommandId> {
    if limits.memory_policy != MemoryPolicy::Auto {
        return None;
    }
    if load.ram_used_percent < limits.act_ram_percent {
        return None;
    }
    if !cooldown_elapsed(state.last_kill_at, now) {
        return None;
    }
    newest_heavy(running_heavy)
}

fn cooldown_elapsed(last_kill_at: Option<OffsetDateTime>, now: OffsetDateTime) -> bool {
    match last_kill_at {
        None => true,
        Some(at) => now - at >= KILL_COOLDOWN,
    }
}

fn newest_heavy(running_heavy: &[(CommandId, OffsetDateTime)]) -> Option<CommandId> {
    running_heavy
        .iter()
        .max_by_key(|(_, started)| *started)
        .map(|(id, _)| *id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::MemoryPolicy;

    fn load(ram_used: u8) -> SystemLoad {
        let mut sample = SystemLoad {
            ram_used_percent: 0,
            ram_total_bytes: 8 << 30,
            ram_available_bytes: 8 << 30,
            swap_used_percent: 1,
            cpu_percent: 15,
            sampled_at: OffsetDateTime::UNIX_EPOCH + Duration::seconds(3),
        };
        sample.ram_used_percent = ram_used;
        sample.ram_available_bytes =
            sample.ram_total_bytes * u64::from(100u8.saturating_sub(ram_used)) / 100;
        sample
    }

    fn limits(policy: MemoryPolicy) -> CommandLimits {
        CommandLimits {
            memory_policy: policy,
            ..CommandLimits::default()
        }
    }

    fn id(n: u8) -> CommandId {
        CommandId::from_uuid(uuid::Uuid::from_u128(u128::from(n)))
    }

    fn at(secs: i64) -> OffsetDateTime {
        OffsetDateTime::UNIX_EPOCH + Duration::seconds(secs)
    }

    fn pair() -> [(CommandId, OffsetDateTime); 2] {
        [(id(1), at(1)), (id(2), at(2))]
    }

    fn decide(
        ram: u8,
        policy: MemoryPolicy,
        heavy: &[(CommandId, OffsetDateTime)],
        state: &GuardState,
        now_secs: i64,
    ) -> GuardOutcome {
        guard_decision(&load(ram), &limits(policy), heavy, state, at(now_secs))
    }

    #[test]
    fn below_warn_keeps_armed() {
        let out = decide(80, MemoryPolicy::Auto, &pair(), &GuardState::default(), 10);
        assert!(!out.warn);
        assert_eq!(out.kill, None);
        assert!(out.next.warn_armed);
    }

    #[test]
    fn warn_crossing_disarms_once() {
        let armed = GuardState::default();
        let first = decide(85, MemoryPolicy::Ask, &pair(), &armed, 10);
        assert!(first.warn);
        assert!(!first.next.warn_armed);
        let second = decide(88, MemoryPolicy::Ask, &pair(), &first.next, 11);
        assert!(!second.warn);
        assert!(!second.next.warn_armed);
    }

    #[test]
    fn rearms_five_points_below_warn() {
        let disarmed = GuardState {
            warn_armed: false,
            last_kill_at: None,
        };
        let out = decide(80, MemoryPolicy::Ask, &pair(), &disarmed, 10);
        assert!(!out.warn);
        assert!(out.next.warn_armed);
    }

    #[test]
    fn act_warn_and_ask_never_kill() {
        for policy in [MemoryPolicy::Warn, MemoryPolicy::Ask] {
            let out = decide(96, policy, &pair(), &GuardState::default(), 10);
            assert!(out.warn);
            assert_eq!(out.kill, None);
        }
    }

    #[test]
    fn act_auto_kills_newest() {
        let out = decide(96, MemoryPolicy::Auto, &pair(), &GuardState::default(), 10);
        assert!(out.warn);
        assert_eq!(out.kill, Some(id(2)));
        assert_eq!(out.next.last_kill_at, Some(at(10)));
    }

    #[test]
    fn cooldown_blocks_then_allows_kill() {
        let state = GuardState {
            warn_armed: false,
            last_kill_at: Some(at(10)),
        };
        let blocked = decide(96, MemoryPolicy::Auto, &pair(), &state, 20);
        assert_eq!(blocked.kill, None);
        let ready = decide(96, MemoryPolicy::Auto, &pair(), &state, 25);
        assert_eq!(ready.kill, Some(id(2)));
        assert_eq!(ready.next.last_kill_at, Some(at(25)));
    }

    #[test]
    fn nothing_running_skips_kill() {
        let out = decide(96, MemoryPolicy::Auto, &[], &GuardState::default(), 10);
        assert!(out.warn);
        assert_eq!(out.kill, None);
    }

    #[test]
    fn sharp_jump_warns_and_kills() {
        let out = decide(
            96,
            MemoryPolicy::Auto,
            &[(id(1), at(1))],
            &GuardState::default(),
            10,
        );
        assert!(out.warn);
        assert_eq!(out.kill, Some(id(1)));
        assert!(!out.next.warn_armed);
        assert_eq!(out.next.last_kill_at, Some(at(10)));
    }
}
