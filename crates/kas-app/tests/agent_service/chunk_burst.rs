//! Streamed text is joined into few events, in order, and the last chunk is never held back.

use super::*;
use kas_domain::AgentEventKind;
use std::time::Duration;

async fn timeline(fx: &Fixture, agent: AgentId) -> Vec<AgentEventKind> {
    fx.deps
        .event_log
        .tail(agent, 0, 1000)
        .await
        .unwrap()
        .into_iter()
        .map(|event| event.kind)
        .collect()
}

fn replies(kinds: &[AgentEventKind]) -> Vec<&str> {
    kinds
        .iter()
        .filter_map(|kind| match kind {
            AgentEventKind::AssistantText { text } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

async fn running() -> (Fixture, tempfile::TempDir, AgentService, AgentId) {
    let fx = fixture();
    let (git, service, agent) = spawn_worker_prompted(&fx, PermissionMode::Manual, "go").await;
    (fx, git, service, agent.id())
}

/// Streams `words` the way a model does: one event each, nothing in between.
async fn stream(fx: &Fixture, agent: AgentId, words: &[&str]) {
    let session = fx.connector.session(agent).unwrap();
    for word in words {
        session
            .emit(AgentEventKind::AssistantText {
                text: (*word).into(),
            })
            .await;
    }
}

async fn think(fx: &Fixture, agent: AgentId, text: &str) {
    let session = fx.connector.session(agent).unwrap();
    session
        .emit(AgentEventKind::Thought { text: text.into() })
        .await;
}

async fn end_turn(fx: &Fixture, agent: AgentId) {
    fx.connector
        .session(agent)
        .unwrap()
        .emit_turn_finished()
        .await;
}

/// The timeline as short words: the text and the events the tests look at.
async fn order(fx: &Fixture, agent: AgentId) -> String {
    timeline(fx, agent)
        .await
        .into_iter()
        .filter_map(|kind| match kind {
            AgentEventKind::AssistantText { text } => Some(format!("text:{text}")),
            AgentEventKind::Thought { text } => Some(format!("thought:{text}")),
            AgentEventKind::UserMessage { text, .. } => Some(format!("user:{text}")),
            AgentEventKind::SessionClosed { .. } => Some("closed".into()),
            AgentEventKind::TurnFinished { .. } => Some("end".into()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("|")
}

/// Waits past the window and checks that the timeline is `order` and no text came later.
async fn assert_nothing_lands_after(fx: &Fixture, agent: AgentId, order_now: &str) {
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert_eq!(order(fx, agent).await, order_now, "nothing lands later");
}

#[tokio::test]
async fn a_burst_of_words_becomes_few_events_with_the_whole_text() {
    let (fx, _git, _service, agent) = running().await;
    let words: Vec<String> = (0..200).map(|n| format!("w{n} ")).collect();
    stream(
        &fx,
        agent,
        &words.iter().map(String::as_str).collect::<Vec<_>>(),
    )
    .await;
    end_turn(&fx, agent).await;

    let kinds = timeline(&fx, agent).await;
    let texts = replies(&kinds);
    assert!(texts.len() <= 5, "{} events for 200 words", texts.len());
    assert_eq!(texts.concat(), words.concat(), "all the text, in order");
    assert!(
        matches!(kinds.last(), Some(AgentEventKind::TurnFinished { .. })),
        "the turn ends after its text: {kinds:?}"
    );
}

#[tokio::test]
async fn the_first_word_after_a_quiet_moment_is_not_delayed() {
    let (fx, _git, _service, agent) = running().await;

    stream(&fx, agent, &["Hi"]).await;

    assert_eq!(replies(&timeline(&fx, agent).await), vec!["Hi"]);
}

#[tokio::test]
async fn a_word_that_waits_for_the_window_is_sent_without_another_event() {
    let (fx, _git, _service, agent) = running().await;
    stream(&fx, agent, &["one ", "two"]).await;

    tokio::time::sleep(Duration::from_millis(250)).await;

    assert_eq!(replies(&timeline(&fx, agent).await).concat(), "one two");
}

#[tokio::test]
async fn another_event_sends_the_waiting_text_first() {
    let (fx, _git, _service, agent) = running().await;
    stream(&fx, agent, &["a", "b"]).await;
    think(&fx, agent, "hm").await;
    stream(&fx, agent, &["c"]).await;
    end_turn(&fx, agent).await;

    let order = order(&fx, agent).await;
    assert!(
        order.ends_with("text:a|text:b|thought:hm|text:c|end")
            || order.ends_with("text:ab|thought:hm|text:c|end"),
        "{order}"
    );
}

#[tokio::test]
async fn a_message_recorded_while_text_waits_comes_after_that_text() {
    let (fx, _git, service, agent) = running().await;
    stream(&fx, agent, &["one ", "two"]).await;

    service.record_user_message(agent, "later").await.unwrap();

    let order = order(&fx, agent).await;
    assert!(
        order.ends_with("text:one |text:two|user:later")
            || order.ends_with("text:one two|user:later"),
        "{order}"
    );
    assert_nothing_lands_after(&fx, agent, &order).await;
}

#[tokio::test]
async fn a_session_closed_while_text_waits_comes_after_that_text() {
    let (fx, _git, service, agent) = running().await;
    // Only an idle agent can sleep: its turn ends, and a late chunk is still waiting.
    end_turn(&fx, agent).await;
    stream(&fx, agent, &["one ", "two"]).await;

    service.sleep(ProjectScope::Owner, agent).await.unwrap();

    let order = order(&fx, agent).await;
    assert!(
        order.ends_with("text:one |text:two|closed") || order.ends_with("text:one two|closed"),
        "{order}"
    );
    assert_nothing_lands_after(&fx, agent, &order).await;
}
