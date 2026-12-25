//! Live steering over `_session/steering`: injected into a running turn, refused otherwise.

use super::*;
use kas_app::SteerOutcome;

/// Starts `script`, opens the scripted long turn and waits for its first chunk.
async fn start_running(script: &str) -> (Arc<dyn AgentSession>, Arc<RecordingSink>) {
    let (session, sink, _connector) = start_session(script).await;
    session
        .prompt(PromptInput::text("a long task"))
        .await
        .expect("prompt");
    sink.wait_for(
        |events| has_assistant_text(events, "start"),
        Duration::from_secs(5),
    )
    .await;
    (session, sink)
}

#[tokio::test]
async fn steering_injects_input_into_the_running_turn() {
    let (session, sink) = start_running("steer.json").await;
    assert!(session.supports_steering());
    let outcome = session
        .steer(PromptInput::text("also check the tests"))
        .await
        .expect("steer");
    assert_eq!(outcome, SteerOutcome::Injected);
    let events = wait_for_text_and_end_turn(&sink, "steered: also check the tests").await;
    assert!(
        has_assistant_text(&events, "steered: also check the tests"),
        "events: {events:?}"
    );
    let finished = events
        .iter()
        .filter(|event| matches!(event, AgentEventKind::TurnFinished { .. }))
        .count();
    assert_eq!(finished, 1, "one turn settles: {events:?}");
    session.close().await.expect("close");
}

#[tokio::test]
async fn steering_without_a_running_turn_reports_not_running() {
    let (session, _sink, _connector) = start_session("steer.json").await;
    let outcome = session
        .steer(PromptInput::text("hello"))
        .await
        .expect("steer");
    assert_eq!(outcome, SteerOutcome::NotRunning);
    session.close().await.expect("close");
}

#[tokio::test]
async fn agent_that_does_not_advertise_steering_is_unsupported() {
    let (session, _sink) = start_running("cancel.json").await;
    assert!(!session.supports_steering());
    let outcome = session
        .steer(PromptInput::text("more"))
        .await
        .expect("steer");
    assert_eq!(outcome, SteerOutcome::Unsupported);
    session.close().await.expect("close");
}
