use super::support::{advance, apply_limit_hit, fixture, hit, now, provider, seed_waiting};
use kas_app::RESET_GRACE;
use kas_domain::{AgentKind, AgentStatus, LimitKind};
use std::time::Duration;
use time::Duration as TimeDuration;

#[tokio::test]
async fn hit_with_reset_schedules_grace() {
    let fx = fixture().await;
    let resets = now(&fx) + TimeDuration::hours(1);
    let agent = seed_waiting(&fx, "w1", AgentKind::Worker, Some(resets)).await;
    hit(&fx, &agent, LimitKind::Window5h, Some(resets)).await;
    let timers = fx.limits.list().await.unwrap();
    assert_eq!(timers.len(), 1);
    assert_eq!(timers[0].provider, provider());
    assert_eq!(
        timers[0].next_check_at,
        resets + TimeDuration::seconds(RESET_GRACE)
    );
    assert_eq!(timers[0].agents, vec![agent.id()]);
}

#[tokio::test]
async fn hit_without_reset_uses_five_minutes() {
    let fx = fixture().await;
    let agent = seed_waiting(&fx, "w2", AgentKind::Worker, None).await;
    let at = now(&fx);
    hit(&fx, &agent, LimitKind::Unknown, None).await;
    let timer = &fx.limits.list().await.unwrap()[0];
    assert_eq!(timer.next_check_at, at + TimeDuration::minutes(5));
    assert_eq!(timer.attempt, 0);
}

#[tokio::test]
async fn second_hit_keeps_later_reset() {
    let fx = fixture().await;
    let early = now(&fx) + TimeDuration::minutes(30);
    let later = now(&fx) + TimeDuration::hours(2);
    let a = seed_waiting(&fx, "a", AgentKind::Worker, Some(early)).await;
    let b = seed_waiting(&fx, "b", AgentKind::Worker, Some(later)).await;
    hit(&fx, &a, LimitKind::Weekly, Some(early)).await;
    hit(&fx, &b, LimitKind::Weekly, Some(later)).await;
    let timer = &fx.limits.list().await.unwrap()[0];
    assert_eq!(timer.resets_at, Some(later));
    assert_eq!(
        timer.next_check_at,
        later + TimeDuration::seconds(RESET_GRACE)
    );
    assert_eq!(timer.agents.len(), 2);
}

#[tokio::test]
async fn same_agent_twice_is_idempotent() {
    let fx = fixture().await;
    let agent = seed_waiting(&fx, "solo", AgentKind::Worker, None).await;
    hit(&fx, &agent, LimitKind::RateLimit, None).await;
    hit(&fx, &agent, LimitKind::RateLimit, None).await;
    let timer = &fx.limits.list().await.unwrap()[0];
    assert_eq!(timer.agents, vec![agent.id()]);
}

#[tokio::test]
async fn backoff_sequence_on_repeated_probe_hits() {
    let fx = fixture().await;
    let agent = seed_waiting(&fx, "probe", AgentKind::Worker, None).await;
    hit(&fx, &agent, LimitKind::Unknown, None).await;
    let expected = [5_i64, 10, 20, 40, 60, 60];
    for minutes in expected {
        let mut timer = fx.limits.list().await.unwrap().remove(0);
        timer.next_check_at = now(&fx);
        timer.agents = vec![agent.id()];
        fx.deps.limit_timers.save(&timer).await.unwrap();
        ensure_waiting(&fx, agent.id()).await;
        fx.limits.tick().await.unwrap();
        ensure_waiting(&fx, agent.id()).await;
        let before = now(&fx);
        fx.limits.tick().await.unwrap();
        let timer = fx.limits.list().await.unwrap().remove(0);
        assert_eq!(
            timer.next_check_at,
            before + TimeDuration::minutes(minutes),
            "backoff minutes {minutes}"
        );
        advance(&fx, Duration::from_secs(1));
    }
}

#[tokio::test]
async fn reconcile_adds_waiting_without_timer() {
    let fx = fixture().await;
    let agent = seed_waiting(&fx, "orphan", AgentKind::Worker, None).await;
    assert_eq!(fx.limits.list().await.unwrap().len(), 0);
    fx.limits.tick().await.unwrap();
    let timers = fx.limits.list().await.unwrap();
    assert_eq!(timers.len(), 1);
    assert_eq!(timers[0].agents, vec![agent.id()]);
    assert_eq!(timers[0].kind, LimitKind::Unknown);
}

async fn ensure_waiting(fx: &super::support::LimitFx, id: kas_domain::AgentId) {
    let agent = fx.deps.agents.get(id).await.unwrap().unwrap();
    if matches!(agent.status(), AgentStatus::WaitingLimit { .. }) {
        return;
    }
    // After a probe the agent may be Running/Idle/Stopped — re-apply LimitHit via helper.
    let _ = apply_limit_hit(fx, id, None).await;
}
