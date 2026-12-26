use super::*;
use kas_domain::TokenUsage;

#[tokio::test]
async fn fake_session_with_usage_emits_token_usage() {
    let (session, sink, _) = start_session("usage.json").await;
    session
        .prompt(PromptInput::text("say hello please"))
        .await
        .expect("prompt");
    let events = sink
        .wait_for(
            |events| {
                events
                    .iter()
                    .any(|event| matches!(event, AgentEventKind::Usage { .. }))
                    && has_turn_finished(events, StopReason::EndTurn)
            },
            Duration::from_secs(5),
        )
        .await;
    let usage = events.iter().find_map(|event| match event {
        AgentEventKind::Usage { usage } => Some(*usage),
        _ => None,
    });
    // Prompt-result usage carries billed input/output/cache counts for the turn.
    assert_eq!(
        usage,
        Some(TokenUsage {
            input: 1200,
            output: 340,
            cache_read: 0,
            cache_write: 0,
        })
    );
    // The `usage_update` is context occupancy: used tokens of the window, kept apart from billing.
    let context = events.iter().find_map(|event| match event {
        AgentEventKind::ContextUsage {
            used_tokens,
            window_tokens,
        } => Some((*used_tokens, *window_tokens)),
        _ => None,
    });
    assert_eq!(context, Some((1200, 1540)), "events: {events:?}");
    session.close().await.expect("close");
}

#[tokio::test]
async fn fake_session_without_usage_emits_no_token_usage() {
    let (session, sink, _) = start_session("basic.json").await;
    session
        .prompt(PromptInput::text("say hello please"))
        .await
        .expect("prompt");
    let events = wait_for_text_and_end_turn(&sink, "hi").await;
    assert!(
        events
            .iter()
            .all(|event| !matches!(event, AgentEventKind::Usage { .. })),
        "events: {events:?}"
    );
    session.close().await.expect("close");
}
