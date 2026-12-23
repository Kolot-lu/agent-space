//! Which idle agents go to sleep on this tick (pure).

use crate::ports::SessionPolicy;
use kas_domain::{AgentId, AgentKind, SleepReason};
use time::{Duration, OffsetDateTime};

/// After its task is done, a worker must be idle this long before it sleeps.
pub(crate) const TASK_DONE_GRACE: Duration = Duration::seconds(30);
/// Low memory: workers idle at least this long sleep.
pub(crate) const LOW_MEMORY_WORKER_IDLE: Duration = Duration::seconds(60);
/// Low memory: coordinators idle at least this long sleep.
pub(crate) const LOW_MEMORY_COORDINATOR_IDLE: Duration = Duration::minutes(5);

/// One idle agent (Idle, or waiting on a limit with a live session).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Candidate {
    pub(crate) agent: AgentId,
    pub(crate) kind: AgentKind,
    /// Waiting on a provider limit (the status stays; only the session closes).
    pub(crate) limit: bool,
    pub(crate) idle_since: OffsetDateTime,
    /// A preview server runs in its workspace: never slept automatically.
    pub(crate) kept_awake: bool,
    /// Its task was approved and it has no other active task.
    pub(crate) task_done: bool,
}

/// Agents to put to sleep, in order. `low_memory`: RAM used percent when at or above the warn
/// threshold.
pub(crate) fn sleep_decision(
    policy: &SessionPolicy,
    candidates: &[Candidate],
    low_memory: Option<u8>,
    now: OffsetDateTime,
) -> Vec<(AgentId, SleepReason)> {
    let mut eligible: Vec<&Candidate> = candidates.iter().filter(|c| !c.kept_awake).collect();
    eligible.sort_by_key(|candidate| candidate.idle_since);
    let mut out = Vec::new();
    if let Some(used_percent) = low_memory {
        let reason = SleepReason::LowMemory { used_percent };
        let tiers: [&dyn Fn(&Candidate) -> bool; 3] = [
            &|c| c.limit,
            &|c| {
                !c.limit
                    && c.kind == AgentKind::Worker
                    && idle_for(c, now) >= LOW_MEMORY_WORKER_IDLE
            },
            &|c| {
                !c.limit
                    && c.kind == AgentKind::Coordinator
                    && idle_for(c, now) >= LOW_MEMORY_COORDINATOR_IDLE
            },
        ];
        for tier in tiers {
            out.extend(
                eligible
                    .iter()
                    .filter(|c| tier(c))
                    .map(|c| (c.agent, reason)),
            );
        }
    }
    for candidate in eligible {
        if out.iter().any(|(agent, _)| *agent == candidate.agent) {
            continue;
        }
        if let Some(reason) = calm_reason(policy, candidate, now) {
            out.push((candidate.agent, reason));
        }
    }
    out
}

fn calm_reason(
    policy: &SessionPolicy,
    candidate: &Candidate,
    now: OffsetDateTime,
) -> Option<SleepReason> {
    let idle = idle_for(candidate, now);
    if candidate.task_done
        && policy.sleep_on_task_done
        && candidate.kind == AgentKind::Worker
        && idle >= TASK_DONE_GRACE
    {
        return Some(SleepReason::TaskDone);
    }
    let minutes = policy.idle_minutes(candidate.kind);
    (minutes > 0 && idle >= Duration::minutes(i64::from(minutes)))
        .then_some(SleepReason::IdleTimeout { minutes })
}

fn idle_for(candidate: &Candidate, now: OffsetDateTime) -> Duration {
    now - candidate.idle_since
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    fn candidate(n: u128, kind: AgentKind, idle_secs: i64) -> Candidate {
        Candidate {
            agent: AgentId::from_uuid(Uuid::from_u128(n)),
            kind,
            limit: false,
            idle_since: NOW - Duration::seconds(idle_secs),
            kept_awake: false,
            task_done: false,
        }
    }

    fn ids(out: &[(AgentId, SleepReason)]) -> Vec<u128> {
        out.iter().map(|(id, _)| id.as_uuid().as_u128()).collect()
    }

    #[test]
    fn idle_timeout_per_kind_and_zero_means_never() {
        let policy = SessionPolicy::default();
        let all = [
            candidate(1, AgentKind::Worker, 15 * 60),
            candidate(2, AgentKind::Worker, 14 * 60),
            candidate(3, AgentKind::Coordinator, 30 * 60),
            candidate(4, AgentKind::Coordinator, 60 * 60),
        ];
        let out = sleep_decision(&policy, &all, None, NOW);
        assert_eq!(ids(&out), vec![4, 1]);
        assert_eq!(out[1].1, SleepReason::IdleTimeout { minutes: 15 });
        let never = SessionPolicy {
            worker_idle_minutes: 0,
            coordinator_idle_minutes: 0,
            ..policy
        };
        assert_eq!(sleep_decision(&never, &all, None, NOW), Vec::new());
    }

    #[test]
    fn task_done_after_grace_for_workers_only() {
        let policy = SessionPolicy::default();
        let mut early = candidate(1, AgentKind::Worker, 10);
        early.task_done = true;
        let mut ready = candidate(2, AgentKind::Worker, 31);
        ready.task_done = true;
        let mut coordinator = candidate(3, AgentKind::Coordinator, 31);
        coordinator.task_done = true;
        let out = sleep_decision(&policy, &[early, ready, coordinator], None, NOW);
        assert_eq!(out, vec![(ready.agent, SleepReason::TaskDone)]);
        let off = SessionPolicy {
            sleep_on_task_done: false,
            ..policy
        };
        assert_eq!(sleep_decision(&off, &[ready], None, NOW), Vec::new());
    }

    #[test]
    fn low_memory_order_limit_then_workers_then_coordinators() {
        let policy = SessionPolicy::default();
        let mut limit = candidate(1, AgentKind::Worker, 1);
        limit.limit = true;
        let fresh_worker = candidate(2, AgentKind::Worker, 30);
        let old_worker = candidate(3, AgentKind::Worker, 300);
        let new_worker = candidate(4, AgentKind::Worker, 90);
        let young_coordinator = candidate(5, AgentKind::Coordinator, 120);
        let old_coordinator = candidate(6, AgentKind::Coordinator, 400);
        let mut kept = candidate(7, AgentKind::Worker, 3000);
        kept.kept_awake = true;
        let all = [
            limit,
            fresh_worker,
            old_worker,
            new_worker,
            young_coordinator,
            old_coordinator,
            kept,
        ];
        let out = sleep_decision(&policy, &all, Some(88), NOW);
        assert_eq!(ids(&out), vec![1, 3, 4, 6]);
        assert!(
            out.iter()
                .all(|(_, reason)| *reason == SleepReason::LowMemory { used_percent: 88 })
        );
    }
}
