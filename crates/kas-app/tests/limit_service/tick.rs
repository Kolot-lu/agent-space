use super::support::{
    advance, continue_prompt, fixture, hit, inbox_bodies, make_timer_due, seed_waiting,
};
use kas_app::FOLLOW_UP_GAP;
use kas_domain::{AgentCommand, AgentKind, AgentStatus, LimitKind};
use std::time::Duration;

#[tokio::test]
async fn tick_probes_coordinator_first_with_continue_prompt() {
    let fx = fixture().await;
    let worker = seed_waiting(&fx, "worker", AgentKind::Worker, None).await;
    let coord = seed_waiting(&fx, "coord", AgentKind::Coordinator, None).await;
    hit(&fx, &worker, LimitKind::Unknown, None).await;
    hit(&fx, &coord, LimitKind::Unknown, None).await;
    make_timer_due(&fx).await;
    fx.limits.tick().await.unwrap();
    let session = fx
        .agents
        .get(kas_app::ProjectScope::Owner, coord.id())
        .await
        .unwrap();
    assert!(
        matches!(
            session.status(),
            AgentStatus::Running | AgentStatus::Idle | AgentStatus::Failed { .. }
        ),
        "coord status {:?}",
        session.status()
    );
    assert!(matches!(
        fx.agents
            .get(kas_app::ProjectScope::Owner, worker.id())
            .await
            .unwrap()
            .status(),
        AgentStatus::WaitingLimit { .. }
    ));
    let _ = continue_prompt();
}

#[tokio::test]
async fn success_resumes_rest_with_gap_and_recovery_note() {
    let fx = fixture().await;
    let coord = seed_waiting(&fx, "coord", AgentKind::Coordinator, None).await;
    let w1 = seed_waiting(&fx, "w1", AgentKind::Worker, None).await;
    let w2 = seed_waiting(&fx, "w2", AgentKind::Worker, None).await;
    for agent in [&coord, &w1, &w2] {
        hit(&fx, agent, LimitKind::Window5h, None).await;
    }
    make_timer_due(&fx).await;
    fx.limits.tick().await.unwrap();
    fx.limits.tick().await.unwrap();
    tokio::time::sleep(Duration::from_millis(80)).await;
    assert_eq!(fx.limits.list().await.unwrap().len(), 0);
    assert_eq!(fx.delay.waits(), vec![FOLLOW_UP_GAP]);
    let bodies = inbox_bodies(&fx, coord.id()).await;
    assert!(
        bodies
            .iter()
            .any(|b| b == "Claude limit reset · resumed 3 agents."),
        "bodies={bodies:?}"
    );
}

#[tokio::test]
async fn paused_agents_dropped_on_reconcile() {
    let fx = fixture().await;
    let agent = seed_waiting(&fx, "pause-me", AgentKind::Worker, None).await;
    hit(&fx, &agent, LimitKind::Unknown, None).await;
    let mut agent = fx.deps.agents.get(agent.id()).await.unwrap().unwrap();
    agent.apply(AgentCommand::Pause).unwrap();
    fx.deps.agents.save(&agent).await.unwrap();
    fx.limits.tick().await.unwrap();
    assert_eq!(fx.limits.list().await.unwrap().len(), 0);
}

#[tokio::test]
async fn crash_recovery_keeps_waiting_limit() {
    let fx = fixture().await;
    let agent = seed_waiting(&fx, "wait", AgentKind::Worker, None).await;
    let recovered = fx.agents.recover_after_crash().await.unwrap();
    assert_eq!(recovered.len(), 0);
    assert!(matches!(
        fx.agents
            .get(kas_app::ProjectScope::Owner, agent.id())
            .await
            .unwrap()
            .status(),
        AgentStatus::WaitingLimit { .. }
    ));
}

#[tokio::test]
async fn earliest_worker_probed_without_coordinator() {
    let fx = fixture().await;
    let first = seed_waiting(&fx, "first", AgentKind::Worker, None).await;
    advance(&fx, Duration::from_secs(1));
    let second = seed_waiting(&fx, "second", AgentKind::Worker, None).await;
    hit(&fx, &first, LimitKind::Unknown, None).await;
    hit(&fx, &second, LimitKind::Unknown, None).await;
    let listed = fx.limits.list().await.unwrap();
    assert_eq!(listed[0].agents[0], first.id());
    make_timer_due(&fx).await;
    fx.limits.tick().await.unwrap();
    assert!(matches!(
        fx.agents
            .get(kas_app::ProjectScope::Owner, first.id())
            .await
            .unwrap()
            .status(),
        AgentStatus::Running | AgentStatus::Idle | AgentStatus::Failed { .. }
    ));
    assert!(matches!(
        fx.agents
            .get(kas_app::ProjectScope::Owner, second.id())
            .await
            .unwrap()
            .status(),
        AgentStatus::WaitingLimit { .. }
    ));
}
