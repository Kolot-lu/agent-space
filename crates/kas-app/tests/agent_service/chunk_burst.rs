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

async fn running() -> (Fixture, tempfile::TempDir, AgentId) {
    let fx = fixture();
    let (git, _service, agent) = spawn_worker_prompted(&fx, PermissionMode::Manual, "go").await;
    (fx, git, agent.id())
}

#[tokio::test]
async fn a_burst_of_words_becomes_few_events_with_the_whole_text() {
    let (fx, _git, agent) = running().await;
    let session = fx.connector.session(agent).unwrap();
    let words: Vec<String> = (0..200).map(|n| format!("w{n} ")).collect();
    for word in &words {
        session
            .emit(AgentEventKind::AssistantText { text: word.clone() })
            .await;
    }
    session.emit_turn_finished().await;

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
    let (fx, _git, agent) = running().await;
    let session = fx.connector.session(agent).unwrap();

    session
        .emit(AgentEventKind::AssistantText { text: "Hi".into() })
        .await;

    assert_eq!(replies(&timeline(&fx, agent).await), vec!["Hi"]);
}

#[tokio::test]
async fn a_word_that_waits_for_the_window_is_sent_without_another_event() {
    let (fx, _git, agent) = running().await;
    let session = fx.connector.session(agent).unwrap();
    session
        .emit(AgentEventKind::AssistantText {
            text: "one ".into(),
        })
        .await;
    session
        .emit(AgentEventKind::AssistantText { text: "two".into() })
        .await;

    tokio::time::sleep(Duration::from_millis(250)).await;

    assert_eq!(replies(&timeline(&fx, agent).await).concat(), "one two");
}

#[tokio::test]
async fn another_event_sends_the_waiting_text_first() {
    let (fx, _git, agent) = running().await;
    let session = fx.connector.session(agent).unwrap();
    session
        .emit(AgentEventKind::AssistantText { text: "a".into() })
        .await;
    session
        .emit(AgentEventKind::AssistantText { text: "b".into() })
        .await;
    session
        .emit(AgentEventKind::Thought { text: "hm".into() })
        .await;
    session
        .emit(AgentEventKind::AssistantText { text: "c".into() })
        .await;
    session.emit_turn_finished().await;

    let kinds: Vec<String> = timeline(&fx, agent)
        .await
        .into_iter()
        .filter_map(|kind| match kind {
            AgentEventKind::AssistantText { text } => Some(format!("text:{text}")),
            AgentEventKind::Thought { text } => Some(format!("thought:{text}")),
            AgentEventKind::TurnFinished { .. } => Some("end".into()),
            _ => None,
        })
        .collect();
    let joined = kinds.join("|");
    assert!(
        joined.ends_with("text:a|text:b|thought:hm|text:c|end")
            || joined.ends_with("text:ab|thought:hm|text:c|end"),
        "{joined}"
    );
}

/// The timeline as short words, text and the event under test only.
async fn order(fx: &Fixture, agent: AgentId) -> String {
    timeline(fx, agent)
        .await
        .into_iter()
        .filter_map(|kind| match kind {
            AgentEventKind::AssistantText { text } => Some(format!("text:{text}")),
            AgentEventKind::UserMessage { text, .. } => Some(format!("user:{text}")),
            AgentEventKind::SessionClosed { .. } => Some("closed".into()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("|")
}

#[tokio::test]
async fn a_message_recorded_while_text_waits_comes_after_that_text() {
    let fx = fixture();
    let (_git, service, agent) = spawn_worker_prompted(&fx, PermissionMode::Manual, "go").await;
    let agent = agent.id();
    let session = fx.connector.session(agent).unwrap();
    for text in ["one ", "two"] {
        session
            .emit(AgentEventKind::AssistantText { text: text.into() })
            .await;
    }

    service.record_user_message(agent, "later").await.unwrap();

    let order = order(&fx, agent).await;
    assert!(
        order.ends_with("text:one |text:two|user:later")
            || order.ends_with("text:one two|user:later"),
        "{order}"
    );
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert!(
        order.ends_with("user:later") && self::order(&fx, agent).await == order,
        "nothing lands after the message"
    );
}

#[tokio::test]
async fn a_session_closed_while_text_waits_comes_after_that_text() {
    let fx = fixture();
    let (_git, service, agent) = spawn_worker_prompted(&fx, PermissionMode::Manual, "go").await;
    let agent = agent.id();
    let session = fx.connector.session(agent).unwrap();
    // Only an idle agent can sleep: its turn ends, and a late chunk is still waiting.
    session.emit_turn_finished().await;
    for text in ["one ", "two"] {
        session
            .emit(AgentEventKind::AssistantText { text: text.into() })
            .await;
    }

    service.sleep(ProjectScope::Owner, agent).await.unwrap();

    let order = order(&fx, agent).await;
    assert!(
        order.ends_with("text:one |text:two|closed") || order.ends_with("text:one two|closed"),
        "{order}"
    );
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert_eq!(
        self::order(&fx, agent).await,
        order,
        "nothing lands after the close"
    );
}
