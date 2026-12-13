//! Behaviour suite for [`EventLog`].

use crate::ports::{Clock, EventLog, IdGen};
use crate::testing::{FixedClock, SequentialIdGen};
use kas_domain::{AgentEventKind, AgentId};
use std::time::Duration;
use time::OffsetDateTime;

/// Runs the generic [`EventLog`] checks against `log`.
///
/// # Panics
/// Panics when an assertion fails (the port violated the contract).
pub async fn run(log: &dyn EventLog) {
    let ids = SequentialIdGen::new();
    let clock = FixedClock::new(OffsetDateTime::UNIX_EPOCH);
    let agent_a = AgentId::from_uuid(ids.next_uuid());
    let agent_b = AgentId::from_uuid(ids.next_uuid());

    assert!(matches!(log.last_seq(agent_a).await, Ok(None)));

    let first = log
        .append(agent_a, clock.now(), AgentEventKind::Started)
        .await;
    assert!(first.is_ok());
    if let Ok(event) = &first {
        assert_eq!(event.seq, 1);
        assert_eq!(event.agent_id, agent_a);
    }

    clock.advance(Duration::from_secs(1));
    let second = log
        .append(
            agent_a,
            clock.now(),
            AgentEventKind::AssistantText { text: "hi".into() },
        )
        .await;
    assert!(second.is_ok());
    if let Ok(event) = second {
        assert_eq!(event.seq, 2);
    }

    let other_first = log
        .append(agent_b, clock.now(), AgentEventKind::Started)
        .await;
    assert!(other_first.is_ok());
    if let Ok(event) = other_first {
        assert_eq!(event.seq, 1);
    }

    assert!(matches!(log.last_seq(agent_a).await, Ok(Some(2))));
    assert!(matches!(log.last_seq(agent_b).await, Ok(Some(1))));

    let full_tail = log.tail(agent_a, 0, 10).await;
    assert!(full_tail.is_ok());
    if let Ok(events) = full_tail {
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].seq, 1);
        assert_eq!(events[1].seq, 2);
    }

    let after_one = log.tail(agent_a, 1, 10).await;
    assert!(after_one.is_ok());
    if let Ok(events) = after_one {
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].seq, 2);
    }

    let limited = log.tail(agent_a, 0, 1).await;
    assert!(limited.is_ok());
    if let Ok(events) = limited {
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].seq, 1);
    }
}
