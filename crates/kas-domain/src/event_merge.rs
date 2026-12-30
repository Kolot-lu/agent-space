//! Reading a timeline back: streamed text chunks become one event.

use crate::event::{AgentEvent, AgentEventKind};

/// Folds consecutive assistant text chunks, and consecutive thought chunks, into one event each.
///
/// The folded event keeps the `seq` and `at` of the first chunk. Usage events that arrive between
/// chunks do not end the run; they follow it, in order. Every other event ends the run and passes
/// through unchanged, so a tool call between two replies keeps them apart.
#[must_use]
pub fn merge_text_chunks(events: Vec<AgentEvent>) -> Vec<AgentEvent> {
    let mut merged = Vec::with_capacity(events.len());
    let mut run: Option<AgentEvent> = None;
    let mut aside: Vec<AgentEvent> = Vec::new();
    for event in events {
        if let Some(open) = run.as_mut()
            && same_chunk_kind(&open.kind, &event.kind)
        {
            join_chunk(&mut open.kind, event.kind);
            continue;
        }
        if run.is_some() && is_usage(&event.kind) {
            aside.push(event);
            continue;
        }
        merged.extend(run.take());
        merged.append(&mut aside);
        if is_chunk(&event.kind) {
            run = Some(event);
        } else {
            merged.push(event);
        }
    }
    merged.extend(run);
    merged.append(&mut aside);
    merged
}

/// Whether `kind` is streamed text: an assistant reply or a thought.
#[must_use]
pub fn is_chunk(kind: &AgentEventKind) -> bool {
    matches!(
        kind,
        AgentEventKind::AssistantText { .. } | AgentEventKind::Thought { .. }
    )
}

fn is_usage(kind: &AgentEventKind) -> bool {
    matches!(
        kind,
        AgentEventKind::Usage { .. } | AgentEventKind::ContextUsage { .. }
    )
}

/// Whether both are assistant text, or both are thoughts.
#[must_use]
pub fn same_chunk_kind(a: &AgentEventKind, b: &AgentEventKind) -> bool {
    matches!(
        (a, b),
        (
            AgentEventKind::AssistantText { .. },
            AgentEventKind::AssistantText { .. }
        ) | (
            AgentEventKind::Thought { .. },
            AgentEventKind::Thought { .. }
        )
    )
}

/// Adds the text of the chunk `next` to the chunk `open`; other kinds are left as they are.
pub fn join_chunk(open: &mut AgentEventKind, next: AgentEventKind) {
    if let (
        AgentEventKind::AssistantText { text } | AgentEventKind::Thought { text },
        AgentEventKind::AssistantText { text: more } | AgentEventKind::Thought { text: more },
    ) = (open, next)
    {
        text.push_str(&more);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AgentId, TokenUsage};
    use time::OffsetDateTime;
    use uuid::Uuid;

    fn event(seq: u64, kind: AgentEventKind) -> AgentEvent {
        AgentEvent {
            agent_id: AgentId::from_uuid(Uuid::nil()),
            seq,
            at: OffsetDateTime::UNIX_EPOCH,
            kind,
        }
    }

    fn text(seq: u64, text: &str) -> AgentEvent {
        event(seq, AgentEventKind::AssistantText { text: text.into() })
    }

    fn thought(seq: u64, text: &str) -> AgentEvent {
        event(seq, AgentEventKind::Thought { text: text.into() })
    }

    fn usage(seq: u64) -> AgentEvent {
        event(
            seq,
            AgentEventKind::Usage {
                usage: TokenUsage::default(),
            },
        )
    }

    #[test]
    fn streamed_words_become_one_event_with_the_first_seq() {
        let words = ["Wor", "ds", " ", "one", " ", "by one"];
        let events: Vec<AgentEvent> = words
            .iter()
            .enumerate()
            .map(|(index, word)| text(index as u64 + 1, word))
            .collect();
        let merged = merge_text_chunks(events);
        assert_eq!(merged, vec![text(1, "Words one by one")]);
    }

    #[test]
    fn a_tool_call_keeps_two_replies_apart() {
        let call = event(
            3,
            AgentEventKind::TurnFinished {
                stop_reason: crate::StopReason::EndTurn,
            },
        );
        let merged = merge_text_chunks(vec![
            text(1, "a"),
            text(2, "b"),
            call.clone(),
            text(4, "c"),
            text(5, "d"),
        ]);
        assert_eq!(merged, vec![text(1, "ab"), call, text(4, "cd")]);
    }

    #[test]
    fn usage_between_chunks_does_not_split_the_reply() {
        let merged = merge_text_chunks(vec![text(1, "a"), usage(2), text(3, "b"), usage(4)]);
        assert_eq!(merged, vec![text(1, "ab"), usage(2), usage(4)]);
    }

    #[test]
    fn thought_and_reply_chunks_stay_separate() {
        let merged = merge_text_chunks(vec![
            thought(1, "x"),
            thought(2, "y"),
            text(3, "a"),
            text(4, "b"),
        ]);
        assert_eq!(merged, vec![thought(1, "xy"), text(3, "ab")]);
    }

    #[test]
    fn other_events_and_the_empty_list_pass_through() {
        assert_eq!(merge_text_chunks(Vec::new()), Vec::new());
        let started = event(1, AgentEventKind::Started);
        assert_eq!(
            merge_text_chunks(vec![started.clone(), usage(2)]),
            vec![started, usage(2)]
        );
    }
}
