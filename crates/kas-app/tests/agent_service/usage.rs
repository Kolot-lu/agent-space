use super::*;
use kas_domain::{AgentEventKind, TokenUsage};

#[tokio::test]
async fn usage_events_accumulate_on_the_agent() {
    let fx = fixture();
    let (_git, service, agent) = spawn_manual_worker(&fx).await;
    let fake = fx.connector.session(agent.id()).unwrap();
    fake.emit(AgentEventKind::Usage {
        usage: TokenUsage {
            input: 1200,
            output: 340,
            cache_read: 10,
            cache_write: 4,
        },
    })
    .await;
    fake.emit(AgentEventKind::Usage {
        usage: TokenUsage {
            input: 8,
            output: 2,
            cache_read: 0,
            cache_write: 0,
        },
    })
    .await;
    let stored = agent_row(&service, agent.id()).await.token_usage();
    assert_eq!(stored.input, 1208);
    assert_eq!(stored.output, 342);
    assert_eq!(stored.cache_read, 10);
    assert_eq!(stored.cache_write, 4);
    assert_eq!(stored.total(), 1564);
}
