use super::support::{fixture, seed_waiting};
use kas_domain::{AgentEventKind, AgentKind, LimitKind};
use time::OffsetDateTime;

#[tokio::test]
async fn latest_limit_kind_finds_hit_past_first_256_events() {
    let fx = fixture().await;
    let agent = seed_waiting(&fx, "long-hist", AgentKind::Worker, None).await;
    let at = OffsetDateTime::UNIX_EPOCH;
    // Fill the log so a naive `tail(0, 256)` would miss the LimitHit appended after.
    for i in 0..310 {
        fx.deps
            .event_log
            .append(
                agent.id(),
                at,
                AgentEventKind::AssistantText {
                    text: format!("filler-{i}"),
                },
            )
            .await
            .unwrap();
    }
    fx.deps
        .event_log
        .append(
            agent.id(),
            at,
            AgentEventKind::LimitHit {
                kind: LimitKind::Weekly,
                resets_at: None,
                message: "weekly limit".into(),
            },
        )
        .await
        .unwrap();
    let kind = fx.limits.latest_limit_kind(agent.id()).await;
    assert_eq!(kind, LimitKind::Weekly);
}

#[tokio::test]
async fn latest_limit_kind_unknown_when_empty() {
    let fx = fixture().await;
    let agent = seed_waiting(&fx, "empty-log", AgentKind::Worker, None).await;
    // seed_waiting does not append LimitHit to the event log.
    assert_eq!(
        fx.limits.latest_limit_kind(agent.id()).await,
        LimitKind::Unknown
    );
}
