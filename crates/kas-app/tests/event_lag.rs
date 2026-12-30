//! A reader that falls behind the bus is told, once, how many events it lost.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::{AppEvent, BroadcastEventBus, EventBus};

#[tokio::test]
async fn a_lagging_reader_is_told_how_many_events_it_missed() {
    let bus = BroadcastEventBus::new(4);
    let mut stream = bus.subscribe();
    for _ in 0..10 {
        bus.publish(AppEvent::SessionSlotsChanged);
    }

    assert!(matches!(
        stream.next().await,
        Some(AppEvent::EventsMissed { missed: 6 })
    ));
    for _ in 0..4 {
        assert!(matches!(
            stream.next().await,
            Some(AppEvent::SessionSlotsChanged)
        ));
    }
}

#[tokio::test]
async fn a_reader_that_keeps_up_is_never_told() {
    let bus = BroadcastEventBus::new(4);
    let mut stream = bus.subscribe();
    for _ in 0..20 {
        bus.publish(AppEvent::SessionSlotsChanged);
        assert!(matches!(
            stream.next().await,
            Some(AppEvent::SessionSlotsChanged)
        ));
    }
}
