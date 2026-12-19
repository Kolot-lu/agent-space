//! Deterministic clock, id generator and recording event bus for tests.

use crate::ports::{Clock, IdGen};
use crate::testing::util::lock;
use crate::{AppEvent, EventBus, EventStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use time::OffsetDateTime;
use uuid::Uuid;

/// Clock fixed at a controllable instant.
pub struct FixedClock {
    now: Mutex<OffsetDateTime>,
}

impl FixedClock {
    /// Creates a clock starting at `start`.
    #[must_use]
    pub fn new(start: OffsetDateTime) -> Self {
        Self {
            now: Mutex::new(start),
        }
    }

    /// Sets the current instant.
    pub fn set(&self, at: OffsetDateTime) {
        *lock(&self.now) = at;
    }

    /// Advances the clock by `duration` when the addition does not overflow.
    pub fn advance(&self, duration: Duration) {
        let Ok(secs) = i64::try_from(duration.as_secs()) else {
            return;
        };
        let delta = time::Duration::seconds(secs)
            + time::Duration::nanoseconds(i64::from(duration.subsec_nanos()));
        let mut now = lock(&self.now);
        if let Some(next) = now.checked_add(delta) {
            *now = next;
        }
    }
}

impl Clock for FixedClock {
    fn now(&self) -> OffsetDateTime {
        *lock(&self.now)
    }
}

/// Id generator that yields `Uuid::from_u128(n)` starting at 1.
#[derive(Default)]
pub struct SequentialIdGen {
    next: Mutex<u128>,
}

impl SequentialIdGen {
    /// Creates a generator whose first id is `Uuid::from_u128(1)`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            next: Mutex::new(1),
        }
    }
}

impl IdGen for SequentialIdGen {
    fn next_uuid(&self) -> Uuid {
        let mut next = lock(&self.next);
        let value = *next;
        *next = next.saturating_add(1);
        Uuid::from_u128(value)
    }
}

/// Event bus that records every published event for assertions.
///
/// Subscribers receive events published after `subscribe` and immediately get `None` when
/// the queue is empty (the stream never waits).
#[derive(Clone, Default)]
pub struct RecordingEventBus {
    events: Arc<Mutex<Vec<AppEvent>>>,
}

impl RecordingEventBus {
    /// Creates an empty recording bus.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a snapshot of every event published so far.
    #[must_use]
    pub fn published(&self) -> Vec<AppEvent> {
        lock(&self.events).clone()
    }

    /// How many [`AppEvent::MemoryChanged`] events were published for `project`.
    #[must_use]
    pub fn memory_changed_count(&self, project: kas_domain::ProjectId) -> usize {
        self.published()
            .into_iter()
            .filter(|event| {
                matches!(
                    event,
                    AppEvent::MemoryChanged { project: seen } if *seen == project
                )
            })
            .count()
    }
}

impl EventBus for RecordingEventBus {
    fn publish(&self, event: AppEvent) {
        lock(&self.events).push(event);
    }

    fn subscribe(&self) -> Box<dyn EventStream> {
        let next_index = lock(&self.events).len();
        Box::new(RecordingEventStream {
            events: Arc::clone(&self.events),
            next_index,
        })
    }
}

struct RecordingEventStream {
    events: Arc<Mutex<Vec<AppEvent>>>,
    next_index: usize,
}

#[async_trait::async_trait]
impl EventStream for RecordingEventStream {
    async fn next(&mut self) -> Option<AppEvent> {
        let events = lock(&self.events);
        if self.next_index >= events.len() {
            return None;
        }
        let event = events[self.next_index].clone();
        self.next_index = self.next_index.saturating_add(1);
        Some(event)
    }
}
