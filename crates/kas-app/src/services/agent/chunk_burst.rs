//! Streamed text reaches the timeline and the UI in short bursts, not one event per chunk.
//!
//! A model streams a few words at a time, hundreds of events for one answer. Each one went to
//! the bus on its own, and a UI connection that fell behind a burst lost events of every kind.
//! The first chunk after a quiet moment goes out at once, so the answer starts showing without
//! delay; chunks that follow within [`WINDOW`] are joined and sent together. Any other event
//! sends what waits first, so the order of the timeline never changes.

use crate::{AppEvent, Deps};
use kas_domain::{AgentEventKind, AgentId};
use std::sync::Arc;
use std::time::{Duration, Instant};
use time::OffsetDateTime;

/// How long streamed text may wait to be joined with the chunks that follow it.
pub(super) const WINDOW: Duration = Duration::from_millis(50);
/// Joined text is sent at once beyond this size.
const MAX_BYTES: usize = 8 * 1024;

pub(super) struct ChunkBurst {
    agent: AgentId,
    deps: Deps,
    state: tokio::sync::Mutex<State>,
}

#[derive(Default)]
struct State {
    waiting: Option<Waiting>,
    last_sent: Option<Instant>,
    timer_armed: bool,
}

/// Text that came in as `kind` (an assistant text or a thought) and is not sent yet.
struct Waiting {
    kind: AgentEventKind,
    at: OffsetDateTime,
}

impl Waiting {
    fn text(&self) -> &str {
        match &self.kind {
            AgentEventKind::AssistantText { text } | AgentEventKind::Thought { text } => text,
            _ => "",
        }
    }

    fn same_kind(&self, other: &AgentEventKind) -> bool {
        matches!(
            (&self.kind, other),
            (
                AgentEventKind::AssistantText { .. },
                AgentEventKind::AssistantText { .. }
            ) | (
                AgentEventKind::Thought { .. },
                AgentEventKind::Thought { .. }
            )
        )
    }

    fn join(&mut self, chunk: AgentEventKind) {
        if let (
            AgentEventKind::AssistantText { text } | AgentEventKind::Thought { text },
            AgentEventKind::AssistantText { text: more } | AgentEventKind::Thought { text: more },
        ) = (&mut self.kind, chunk)
        {
            text.push_str(&more);
        }
    }
}

/// Whether `kind` is streamed text that may wait to be joined.
pub(super) fn is_chunk(kind: &AgentEventKind) -> bool {
    matches!(
        kind,
        AgentEventKind::AssistantText { .. } | AgentEventKind::Thought { .. }
    )
}

impl ChunkBurst {
    pub(super) fn new(agent: AgentId, deps: Deps) -> Arc<Self> {
        Arc::new(Self {
            agent,
            deps,
            state: tokio::sync::Mutex::new(State::default()),
        })
    }

    /// Takes one streamed chunk: sent now when nothing was sent lately, else joined with the
    /// chunks around it and sent when the window ends.
    pub(super) async fn push(self: &Arc<Self>, chunk: AgentEventKind, at: OffsetDateTime) {
        let mut state = self.state.lock().await;
        if state
            .waiting
            .as_ref()
            .is_some_and(|waiting| !waiting.same_kind(&chunk))
        {
            self.send(&mut state).await;
        }
        match &mut state.waiting {
            Some(waiting) => waiting.join(chunk),
            None => state.waiting = Some(Waiting { kind: chunk, at }),
        }
        let quiet = state.last_sent.is_none_or(|sent| sent.elapsed() >= WINDOW);
        let big = state
            .waiting
            .as_ref()
            .is_some_and(|waiting| waiting.text().len() >= MAX_BYTES);
        if quiet || big {
            self.send(&mut state).await;
        } else if !state.timer_armed {
            state.timer_armed = true;
            let wait = WINDOW.saturating_sub(state.last_sent.map_or(WINDOW, |sent| sent.elapsed()));
            let burst = Arc::clone(self);
            tokio::spawn(async move {
                tokio::time::sleep(wait).await;
                burst.flush().await;
            });
        }
    }

    /// Sends what waits. Called before any other event is recorded, so the timeline keeps its
    /// order.
    pub(super) async fn flush(&self) {
        let mut state = self.state.lock().await;
        state.timer_armed = false;
        self.send(&mut state).await;
    }

    async fn send(&self, state: &mut State) {
        let Some(waiting) = state.waiting.take() else {
            return;
        };
        state.last_sent = Some(Instant::now());
        if let Ok(event) = self
            .deps
            .event_log
            .append(self.agent, waiting.at, waiting.kind)
            .await
        {
            self.deps
                .bus
                .publish(AppEvent::AgentEventAppended { event });
        }
    }
}
